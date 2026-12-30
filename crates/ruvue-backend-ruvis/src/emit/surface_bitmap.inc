        for (key, reader) in &mut self.bitmap_readers {
            let Some(bitmap) = reader.latest(|w,h,rgba| {
                ui::SurfaceBitmap::rgba8(w,h,rgba).map_err(|e| format!("Bitmap frame: {e:?}"))
            })? else { continue };
            _scene.set_surface_bitmap(self.mounted[key].handle, Some(bitmap))
                .map_err(|e| format!("Bitmap presentation: {e:?}"))?;
        }
