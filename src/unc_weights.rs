//! Eval-reliability readout, fitted 21 Dec 2026 (ridge, main net frozen) on
//! 8.6k search-tree nodes (non-PV, depth <= 7) of L1008 positions to predict
//! ln(1 + |depth-8 score - depth-1 score|) in search units; held-out check on
//! val-g19 tree nodes: Spearman 0.34 (cheap hand features 0.29).
pub(crate) const UNC_ON: bool = false;
pub(crate) const UNC_B: [f32; 8] = [2.9926, 2.9472, 2.6771, 3.6726, 3.8193, 3.4297, 3.4706, 2.6947];
pub(crate) const UNC_W: [f32; 64] = [0.1362, 0.0634, 0.2215, -0.0862, 0.2074, 0.1275, 0.3146, -0.0751, 0.1739, -0.0991, 0.0343, -0.1545, 0.1357, 0.1485, 0.2901, 0.0547, -0.0202, 0.1901, -0.0122, 0.1716, 0.0052, 0.1100, 0.1765, -0.0212, -0.4425, 0.0905, -0.1498, 0.2416, -0.2510, -0.0049, -0.2603, 0.1902, -0.1528, -0.0603, -0.1032, 0.3624, -0.0787, 0.4110, -0.2745, 0.2299, -0.0105, -0.1776, -0.0703, 0.4746, -0.0511, 0.1468, -0.0036, 0.1582, 0.1536, 0.0877, -0.1951, -0.0420, 0.5673, -0.1688, 0.2223, 0.1658, 0.1342, 0.1466, -0.1198, 0.1514, -0.0003, -0.1996, 0.0775, -0.2763];
#[allow(dead_code)]
pub(crate) const UNC_CE: f32 = 0.0728;
#[allow(dead_code)]
pub(crate) const UNC_CE2: f32 = -0.0077;
pub(crate) const UNC_LO: f32 = 2.0;
pub(crate) const UNC_STEP: f32 = 0.125;
pub(crate) const UNC_MEAN: f32 = 3.94;
