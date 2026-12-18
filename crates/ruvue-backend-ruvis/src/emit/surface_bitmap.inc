        for (key, reader) in &self.bitmap_readers {
            let Some(frame) = reader.latest() else { continue };
            let bitmap = ui::SurfaceBitmap::from_rgba8(frame.width, frame.height, &frame.rgba)
                .map_err(|e| format!("Bitmap frame: {e:?}"))?;
            _scene.set_surface_bitmap(self.mounted[key].handle, Some(bitmap))
                .map_err(|e| format!("Bitmap presentation: {e:?}"))?;
        }
