use tl_core::evidence::Pixels;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

/// Screenshots larger than this many pixels aren't decoded, to keep a comparison quick.
const MAX_PIXELS: usize = 12_000_000;

/// Decodes a PNG or JPEG screenshot to RGBA. Other formats give `None`.
pub fn decode(bytes: &[u8]) -> Option<Pixels> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        png(bytes)
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        jpeg(bytes)
    } else {
        None
    }
}

fn png(bytes: &[u8]) -> Option<Pixels> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::ALPHA | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let (w, h) = { let i = reader.info(); (i.width, i.height) };
    if (w as usize) * (h as usize) > MAX_PIXELS {
        return None;
    }
    let mut buf = vec![0; reader.output_buffer_size()?];
    let out = reader.next_frame(&mut buf).ok()?;
    let data = &buf[..out.buffer_size()];
    let rgba = match out.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => data.as_chunks::<3>().0.iter().flat_map(|&[r, g, b]| [r, g, b, 255]).collect(),
        png::ColorType::GrayscaleAlpha => data.as_chunks::<2>().0.iter().flat_map(|&[g, a]| [g, g, g, a]).collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    Some(Pixels { width: out.width, height: out.height, rgba })
}

fn jpeg(bytes: &[u8]) -> Option<Pixels> {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    decoder.decode_headers().ok()?;
    let info = decoder.info()?;
    if (info.width as usize) * (info.height as usize) > MAX_PIXELS {
        return None;
    }
    let rgba = decoder.decode().ok()?;
    Some(Pixels { width: info.width as u32, height: info.height as u32, rgba })
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn png_bytes(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, w, h);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            let mut writer = enc.write_header().expect("header");
            let data: Vec<u8> = (0..w * h).flat_map(|_| rgb).collect();
            writer.write_image_data(&data).expect("data");
        }
        out
    }

    #[test]
    fn decodes_png_to_rgba_and_skips_other_files() {
        let p = decode(&png_bytes(3, 2, [10, 20, 30])).expect("png");
        assert_eq!((p.width, p.height, p.rgba.len()), (3, 2, 24));
        assert_eq!(&p.rgba[..4], &[10, 20, 30, 255]);
        assert!(decode(b"GIF89a").is_none());
        assert!(decode(&[0xFF, 0xD8, 0, 0]).is_none(), "a broken jpeg is no image");
    }

    #[test]
    fn decodes_jpeg_and_tells_a_new_color_from_compression_noise() {
        let red = decode(include_bytes!("fixtures/red-16.jpg")).expect("jpeg");
        assert_eq!((red.width, red.height, red.rgba.len()), (16, 16, 16 * 16 * 4));
        let p = &red.rgba[..4];
        assert!(p[0] > 180 && p[1] < 100 && p[2] < 100 && p[3] == 255, "reads as red: {p:?}");
        let noisy = decode(include_bytes!("fixtures/red-16-low.jpg")).expect("jpeg");
        let blue = decode(include_bytes!("fixtures/blue-16.jpg")).expect("jpeg");
        assert!(tl_core::evidence::pixel_change(&red, &noisy) <= tl_core::evidence::SCREEN_CHANGED, "lower quality alone is not a change");
        assert!(tl_core::evidence::pixel_change(&red, &blue) > 0.9);
    }
}
