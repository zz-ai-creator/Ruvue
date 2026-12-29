//! Frame submission is synchronous. Draw handles resolve against the same retained scene.
use super::*;

pub(super) struct Frame<'a> {
    pub commands: &'a [Draw],
    pub regions: &'a [Rect],
}

#[cfg(any(test, feature = "vulkan"))]
pub(super) trait RenderBackend {
    fn submit(
        &mut self,
        frame: Frame<'_>,
        scene: &mut Scene,
        stats: &mut Stats,
    ) -> Result<(), Error>;
}

impl Scene {
    pub(super) fn submit(&mut self, regions: &[Rect], stats: &mut Stats) -> Result<(), Error> {
        self.submit_raster(regions, stats, None)
    }

    /// Skia is the UI rasterizer. Disabling direct mode requests an owned buffer.
    pub fn set_skia_renderer(&mut self, enable: bool) {
        if !enable {
            self.set_direct_present(false);
        }
    }

    /// Opt into direct CPU presentation. This enables Skia for the scene.
    /// Disabling direct presentation keeps the selected renderer.
    /// Window callbacks cannot use pixels()
    /// for readback in this mode. Call render() for an owned snapshot.
    pub fn set_direct_present(&mut self, enable: bool) {
        if self.direct_present == enable {
            return;
        }
        self.direct_present = enable;
        if enable && !cfg!(feature = "vulkan") {
            self.pixels = Vec::new();
        } else {
            self.resize_backing();
        }
        self.retained = Default::default();
        self.invalidate_layers();
    }

    /// Render to the caller's packed XRGB buffer. Only pass preserved=true if
    /// its contents match this scene's last successful frame at this size.
    /// After presentation failure pass false on the next call.
    pub fn render_into_xrgb(
        &mut self,
        target: &mut [u32],
        preserved: bool,
    ) -> Result<Stats, Error> {
        if target.len() != self.width as usize * self.height as usize {
            return Err(Error::Surface);
        }
        if !preserved || !self.pixels.is_empty() || !self.retained.active {
            self.retained = Default::default();
            self.invalidate_layers();
        }
        self.pixels = Vec::new();
        self.render_to(|s, r, stats| s.submit_raster(r, stats, Some(target)))
    }

    fn submit_raster(
        &mut self,
        regions: &[Rect],
        stats: &mut Stats,
        target: Option<&mut [u32]>,
    ) -> Result<(), Error> {
        if target.as_ref().map_or(self.pixels.len(), |t| t.len())
            != self.width as usize * self.height as usize
        {
            return Err(Error::Surface);
        }
        let mut owned = std::mem::take(&mut self.pixels);
        let pixels = target.unwrap_or(&mut owned);
        let mut retained = std::mem::take(&mut self.retained);
        retained.budget = self.cache_limit * 4;
        let commands = std::mem::take(&mut self.list);
        let result = retained.paint(
            Frame {
                commands: &commands,
                regions,
            },
            self,
            stats,
            pixels,
        );
        self.list = commands;
        self.pixels = owned;
        match result {
            Ok(()) => {
                self.retained = retained;
                Ok(())
            }
            Err(e) => {
                self.invalidate_layers();
                Err(e)
            }
        }
    }

    #[cfg(any(test, feature = "vulkan"))]
    pub(super) fn dispatch_frame(
        &mut self,
        backend: &mut impl RenderBackend,
        regions: &[Rect],
        stats: &mut Stats,
    ) -> Result<(), Error> {
        let commands = std::mem::take(&mut self.list);
        let result = backend.submit(
            Frame {
                commands: &commands,
                regions,
            },
            self,
            stats,
        );
        self.list = commands;
        result
    }

    /// Limit retained recordings and backdrop storage per scene, in bytes.
    /// The default is 16 MiB. Zero disables reuse. Live group snapshots are separate.
    pub fn set_render_cache_budget(&mut self, bytes: usize) {
        if bytes / 4 < self.cache_limit {
            self.gradients.trim(bytes / 4 * 4);
        }
        if self.render_cache_bytes() > bytes / 4 * 4 || (bytes < 4 && self.cache_limit != 0) {
            self.retained = Default::default();
            self.invalidate_layers();
        }
        self.cache_limit = bytes / 4;
    }

    /// Estimated Skia recording and retained backdrop bytes.
    pub fn render_cache_bytes(&self) -> usize {
        self.retained.bytes() + self.gradients.bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn skia_records_release_on_pressure() {
        let mut scene = Scene::new(128, 96, 1.).unwrap();
        scene
            .append(
                scene.root(),
                Style {
                    size: taffy::Size {
                        width: taffy::prelude::length(64.),
                        height: taffy::prelude::length(64.),
                    },
                    ..Default::default()
                },
                Visual::Panel(Ink::Rgb(0x223344), 5.),
            )
            .unwrap();
        scene.render().unwrap();
        assert!(scene.render_cache_bytes() > 0);
        let expected = scene.pixels().to_vec();
        scene.trim_window_caches();
        assert_eq!(scene.render_cache_bytes(), 0);
        scene.render().unwrap();
        assert_eq!(scene.pixels(), expected);
    }
    #[test]
    fn failed_backend_preserves_commands_and_can_retry() {
        struct Reject;
        impl RenderBackend for Reject {
            fn submit(
                &mut self,
                frame: Frame<'_>,
                scene: &mut Scene,
                _: &mut Stats,
            ) -> Result<(), Error> {
                assert_eq!(frame.commands[0].node, scene.root());
                assert_eq!(frame.regions.len(), 1);
                Err(Error::Surface)
            }
        }
        let mut scene = Scene::new(20, 20, 1.).unwrap();
        let mut stats = scene.render().unwrap();
        let commands = scene.display_list().to_vec();
        let regions = stats.regions.clone();
        assert_eq!(
            scene.dispatch_frame(&mut Reject, &regions, &mut stats),
            Err(Error::Surface)
        );
        assert_eq!(scene.display_list(), commands);
        scene.submit(&regions, &mut stats).unwrap();
        assert_eq!(scene.display_list(), commands);
    }
}
