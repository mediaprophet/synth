// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

use super::errors::CmafError;

/// Master and delivery color grading transfer characteristics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ColorGradingTransfer {
    /// HDR10: ITU-R BT.2020 primaries (9), SMPTE ST 2084 PQ transfer (16), BT.2020-NCL matrix (9).
    Hdr10Pq,
    /// HLG: ITU-R BT.2020 primaries (9), ARIB STD-B67 HLG transfer (18), BT.2020-NCL matrix (9).
    HlgBt2100,
    /// SDR delivery trim: ITU-R BT.709 primaries (1), BT.709 transfer (1), BT.709 matrix (1).
    SdrBt709,
}

impl ColorGradingTransfer {
    pub fn nclx(self) -> NclxColorInfo {
        match self {
            Self::Hdr10Pq => NclxColorInfo::hdr10_bt2020_pq(),
            Self::HlgBt2100 => NclxColorInfo::hlg_bt2100(),
            Self::SdrBt709 => NclxColorInfo::sdr_bt709(),
        }
    }

    pub fn is_hdr(self) -> bool {
        !matches!(self, Self::SdrBt709)
    }

    pub fn hls_video_range(self) -> &'static str {
        match self {
            Self::Hdr10Pq => "PQ",
            Self::HlgBt2100 => "HLG",
            Self::SdrBt709 => "SDR",
        }
    }

    pub fn recommended_bit_depth(self) -> u8 {
        match self {
            Self::Hdr10Pq | Self::HlgBt2100 => 10,
            Self::SdrBt709 => 8,
        }
    }
}

/// ISO/IEC 14496-12 §12.1.5 `colr` (`nclx`) payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NclxColorInfo {
    pub colour_primaries: u16,
    pub transfer_characteristics: u16,
    pub matrix_coefficients: u16,
    pub full_range: bool,
}

impl NclxColorInfo {
    pub fn hdr10_bt2020_pq() -> Self {
        Self {
            colour_primaries: 9,
            transfer_characteristics: 16,
            matrix_coefficients: 9,
            full_range: false,
        }
    }

    pub fn hlg_bt2100() -> Self {
        Self {
            colour_primaries: 9,
            transfer_characteristics: 18,
            matrix_coefficients: 9,
            full_range: false,
        }
    }

    pub fn sdr_bt709() -> Self {
        Self {
            colour_primaries: 1,
            transfer_characteristics: 1,
            matrix_coefficients: 1,
            full_range: false,
        }
    }

    pub fn is_hdr10_pq(self) -> bool {
        self.colour_primaries == 9
            && self.transfer_characteristics == 16
            && self.matrix_coefficients == 9
    }

    pub fn transfer_enum(self) -> ColorGradingTransfer {
        if self.transfer_characteristics == 16 {
            ColorGradingTransfer::Hdr10Pq
        } else if self.transfer_characteristics == 18 {
            ColorGradingTransfer::HlgBt2100
        } else {
            ColorGradingTransfer::SdrBt709
        }
    }
}

/// SMPTE ST 2086 / ISO/IEC 14496-12 §12.1.6 `mdcv` (Mastering Display Colour Volume).
///
/// Chromaticity coordinates are encoded in `1 / 50,000` units (`0.00002`);
/// luminance values are encoded in `1 / 10,000` cd/m^2 (`0.0001` nit).
/// Primaries follow the ISO-BMFF / H.265 SEI channel order: Green, Blue, Red.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MasteringDisplayColorVolume {
    pub green_x: u16,
    pub green_y: u16,
    pub blue_x: u16,
    pub blue_y: u16,
    pub red_x: u16,
    pub red_y: u16,
    pub white_x: u16,
    pub white_y: u16,
    pub max_luminance_10000ths: u32,
    pub min_luminance_10000ths: u32,
}

impl MasteringDisplayColorVolume {
    /// Display P3 D65 mastering monitor at 1000 cd/m^2 peak, 0.0001 cd/m^2 black floor.
    pub fn display_p3_d65_1000nit() -> Self {
        Self {
            green_x: 13_250,
            green_y: 34_500,
            blue_x: 7_500,
            blue_y: 3_000,
            red_x: 34_000,
            red_y: 16_000,
            white_x: 15_635,
            white_y: 16_450,
            max_luminance_10000ths: 10_000_000,
            min_luminance_10000ths: 1,
        }
    }

    /// ITU-R BT.2020 D65 mastering monitor at 1000 cd/m^2 peak, 0.0001 cd/m^2 black floor.
    pub fn bt2020_d65_1000nit() -> Self {
        Self {
            green_x: 8_500,
            green_y: 39_850,
            blue_x: 6_550,
            blue_y: 2_300,
            red_x: 35_400,
            red_y: 14_600,
            white_x: 15_635,
            white_y: 16_450,
            max_luminance_10000ths: 10_000_000,
            min_luminance_10000ths: 1,
        }
    }

    /// Build `mdcv` from CIE 1931 xy primaries and min/max luminance in nits (cd/m^2).
    #[allow(clippy::too_many_arguments)]
    pub fn from_chromaticities_nits(
        green_xy: [f64; 2],
        blue_xy: [f64; 2],
        red_xy: [f64; 2],
        white_xy: [f64; 2],
        max_nits: f64,
        min_nits: f64,
    ) -> Result<Self, CmafError> {
        let to_50k = |v: f64, label: &str| -> Result<u16, CmafError> {
            if !v.is_finite() || v <= 0.0 || v > 1.0 {
                return Err(CmafError::InvalidConfig(format!(
                    "mdcv {label} chromaticity {v} must be in (0.0, 1.0]"
                )));
            }
            let scaled = (v * 50_000.0).round();
            if scaled < 1.0 || scaled > f64::from(u16::MAX) {
                return Err(CmafError::InvalidConfig(format!(
                    "mdcv {label} chromaticity out of u16 range: {scaled}"
                )));
            }
            Ok(scaled as u16)
        };
        if !max_nits.is_finite() || !min_nits.is_finite() || min_nits <= 0.0 || max_nits <= min_nits
        {
            return Err(CmafError::InvalidConfig(format!(
                "mdcv luminance bounds invalid: min={min_nits}, max={max_nits}"
            )));
        }
        let max_lum = (max_nits * 10_000.0).round();
        let min_lum = (min_nits * 10_000.0).round();
        if max_lum > f64::from(u32::MAX) || min_lum < 1.0 || max_lum <= min_lum {
            return Err(CmafError::InvalidConfig(
                "mdcv luminance out of 1/10000 nit u32 range".to_string(),
            ));
        }

        Ok(Self {
            green_x: to_50k(green_xy[0], "green_x")?,
            green_y: to_50k(green_xy[1], "green_y")?,
            blue_x: to_50k(blue_xy[0], "blue_x")?,
            blue_y: to_50k(blue_xy[1], "blue_y")?,
            red_x: to_50k(red_xy[0], "red_x")?,
            red_y: to_50k(red_xy[1], "red_y")?,
            white_x: to_50k(white_xy[0], "white_x")?,
            white_y: to_50k(white_xy[1], "white_y")?,
            max_luminance_10000ths: max_lum as u32,
            min_luminance_10000ths: min_lum as u32,
        })
    }

    pub fn validate(self) -> Result<(), CmafError> {
        if self.max_luminance_10000ths == 0
            || self.min_luminance_10000ths == 0
            || self.max_luminance_10000ths <= self.min_luminance_10000ths
        {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "mdcv".to_string(),
                detail: format!(
                    "invalid luminance range: max={}, min={}",
                    self.max_luminance_10000ths, self.min_luminance_10000ths
                ),
            });
        }
        if self.white_x == 0 || self.white_y == 0 {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "mdcv".to_string(),
                detail: "white point must be non-zero".to_string(),
            });
        }
        Ok(())
    }

    /// Format as `x265` `-x265-params master-display=...` argument (`G(x,y)B(x,y)R(x,y)WP(x,y)L(max,min)`).
    pub fn to_x265_master_display_arg(self) -> String {
        format!(
            "G({},{})B({},{})R({},{})WP({},{})L({},{})",
            self.green_x,
            self.green_y,
            self.blue_x,
            self.blue_y,
            self.red_x,
            self.red_y,
            self.white_x,
            self.white_y,
            self.max_luminance_10000ths,
            self.min_luminance_10000ths
        )
    }

    /// Format as `libsvtav1` `-svtav1-params mastering-display=...` argument (decimal xy + nits).
    pub fn to_svtav1_master_display_arg(self) -> String {
        let xy = |v: u16| f64::from(v) / 50_000.0;
        let nit = |v: u32| f64::from(v) / 10_000.0;
        format!(
            "G({:.4},{:.4})B({:.4},{:.4})R({:.4},{:.4})WP({:.4},{:.4})L({:.4},{:.4})",
            xy(self.green_x),
            xy(self.green_y),
            xy(self.blue_x),
            xy(self.blue_y),
            xy(self.red_x),
            xy(self.red_y),
            xy(self.white_x),
            xy(self.white_y),
            nit(self.max_luminance_10000ths),
            nit(self.min_luminance_10000ths),
        )
    }
}

/// CTA-861.3 / ISO/IEC 14496-12 §12.1.7 `clli` (Content Light Level Information).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ContentLightLevelInfo {
    pub max_content_light_level: u16,
    pub max_pic_average_light_level: u16,
}

impl ContentLightLevelInfo {
    pub fn hdr10_1000_400() -> Self {
        Self {
            max_content_light_level: 1_000,
            max_pic_average_light_level: 400,
        }
    }

    pub fn validate(self) -> Result<(), CmafError> {
        if self.max_content_light_level == 0 {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "clli".to_string(),
                detail: "max_content_light_level must be > 0 when clli box is present".to_string(),
            });
        }
        if self.max_pic_average_light_level > self.max_content_light_level {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "clli".to_string(),
                detail: format!(
                    "MaxFALL ({}) exceeds MaxCLL ({})",
                    self.max_pic_average_light_level, self.max_content_light_level
                ),
            });
        }
        Ok(())
    }

    pub fn to_x265_max_cll_arg(self) -> String {
        format!(
            "{},{}",
            self.max_content_light_level, self.max_pic_average_light_level
        )
    }

    pub fn to_svtav1_content_light_arg(self) -> String {
        format!(
            "{},{}",
            self.max_content_light_level, self.max_pic_average_light_level
        )
    }
}
