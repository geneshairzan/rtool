//! Color math. The portal hands back RGB in the [0, 1] range; everything
//! else is derived here and kept pure (no GTK) so it is unit-testable.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgb {
    pub r: f64,
    pub g: f64,
    pub b: f64,
}

impl Rgb {
    pub fn new(r: f64, g: f64, b: f64) -> Self {
        Self {
            r: r.clamp(0.0, 1.0),
            g: g.clamp(0.0, 1.0),
            b: b.clamp(0.0, 1.0),
        }
    }

    /// All user-facing representations in display order.
    pub fn formats(&self) -> [(&'static str, String); 5] {
        [
            ("HEX", self.hex()),
            ("RGB", self.rgb()),
            ("HSL", self.hsl()),
            ("HSV", self.hsv()),
            ("CMYK", self.cmyk()),
        ]
    }

    fn rgb8(&self) -> (u8, u8, u8) {
        let c = |x: f64| (x * 255.0).round() as u8;
        (c(self.r), c(self.g), c(self.b))
    }

    pub fn hex(&self) -> String {
        let (r, g, b) = self.rgb8();
        format!("#{r:02X}{g:02X}{b:02X}")
    }

    pub fn rgb(&self) -> String {
        let (r, g, b) = self.rgb8();
        format!("rgb({r}, {g}, {b})")
    }

    fn min_max(&self) -> (f64, f64) {
        let max = self.r.max(self.g).max(self.b);
        let min = self.r.min(self.g).min(self.b);
        (min, max)
    }

    pub fn hsl(&self) -> String {
        let (min, max) = self.min_max();
        let l = (max + min) / 2.0;
        let d = max - min;
        if d == 0.0 {
            return format!("hsl(0, 0%, {:.0}%)", l * 100.0);
        }
        let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
        format!("hsl({:.0}, {:.0}%, {:.0}%)", self.hue(max, d), s * 100.0, l * 100.0)
    }

    pub fn hsv(&self) -> String {
        let (_, max) = self.min_max();
        let d = max - self.r.min(self.g).min(self.b);
        let s = if max == 0.0 { 0.0 } else { d / max };
        format!("hsv({:.0}, {:.0}%, {:.0}%)", self.hue(max, d), s * 100.0, max * 100.0)
    }

    pub fn cmyk(&self) -> String {
        let (r, g, b) = (self.r, self.g, self.b);
        let k = 1.0 - r.max(g).max(b);
        if k >= 1.0 {
            return "cmyk(0%, 0%, 0%, 100%)".into();
        }
        let c = (1.0 - r - k) / (1.0 - k);
        let m = (1.0 - g - k) / (1.0 - k);
        let y = (1.0 - b - k) / (1.0 - k);
        format!(
            "cmyk({:.0}%, {:.0}%, {:.0}%, {:.0}%)",
            c * 100.0,
            m * 100.0,
            y * 100.0,
            k * 100.0
        )
    }

    fn hue(&self, max: f64, d: f64) -> f64 {
        if d == 0.0 {
            return 0.0;
        }
        let h = if max == self.r {
            60.0 * (((self.g - self.b) / d) % 6.0)
        } else if max == self.g {
            60.0 * ((self.b - self.r) / d + 2.0)
        } else {
            60.0 * ((self.r - self.g) / d + 4.0)
        };
        if h < 0.0 { h + 360.0 } else { h }
    }
}

#[cfg(test)]
mod tests {
    use super::Rgb;

    fn rgb(r: f64, g: f64, b: f64) -> Rgb {
        Rgb::new(r, g, b)
    }

    #[test]
    fn red_primary() {
        assert_eq!(rgb(1.0, 0.0, 0.0).hex(), "#FF0000");
        assert_eq!(rgb(1.0, 0.0, 0.0).rgb(), "rgb(255, 0, 0)");
        assert_eq!(rgb(1.0, 0.0, 0.0).hsl(), "hsl(0, 100%, 50%)");
        assert_eq!(rgb(1.0, 0.0, 0.0).hsv(), "hsv(0, 100%, 100%)");
        assert_eq!(rgb(1.0, 0.0, 0.0).cmyk(), "cmyk(0%, 100%, 100%, 0%)");
    }

    #[test]
    fn achromatic_endpoints() {
        assert_eq!(rgb(0.0, 0.0, 0.0).hex(), "#000000");
        assert_eq!(rgb(0.0, 0.0, 0.0).cmyk(), "cmyk(0%, 0%, 0%, 100%)");
        assert_eq!(rgb(1.0, 1.0, 1.0).hex(), "#FFFFFF");
        assert_eq!(rgb(1.0, 1.0, 1.0).hsl(), "hsl(0, 0%, 100%)");
    }
}
