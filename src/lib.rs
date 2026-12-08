#![forbid(unsafe_code)]
//! SigmaOS-drivers-pack — linux-firmware & driver package inventory.
//!
//! Scans /lib/firmware for firmware blobs (by vendor prefix),
//! linux-firmware package contents, and iwlwifi/ath/cxgb4-style
//! driver firmware requirements vs what's installed.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Firmware vendor prefixes (directory names under /lib/firmware).
#[allow(dead_code)]
pub const VENDORS: &[&str] = &[
    "intel",
    "amd",
    "nvidia",
    "realtek",
    "mediatek",
    "qualcomm",
    "broadcom",
    "marvell",
    "cavium",
    "qlogic",
    "chelsio",
    "mellanox",
    "ti",
    "nxp",
    "st",
    "arm",
    "cirrus",
    "adi",
    "asihpi",
    "atmel",
    "b2c2",
    "cxgb3",
    "cxgb4",
    "dabusb",
    "dvbstar",
    "dvb-usb",
    "emi26",
    "emi62",
    "ene-ub6250",
    "f2681",
    "go7007",
    "imgtec",
    "intel/avs",
    "isci",
    "ivsc",
    "korg",
    "matrox",
    "moxa",
    "mwl8k",
    "netronome",
    "nuclei",
    "ositech",
    "qca",
    "qt1010",
    "r128",
    "radeon",
    "rsi",
    "rt73",
    "rtlwifi",
    "rtsx",
    "s2250",
    "s5p-mfc",
    "siano",
    "sisusbvga",
    "sms",
    "sunxi",
    "tehuti",
    "tlv320aic32x4",
    "tms380",
    "ttusb",
    "usbdux",
    "usbduxsigma",
    "usx2y",
    "v4l-cx2341x",
    "vicam",
    "vx",
    "whence",
    "wizard",
    "xhci",
    "xhci_pi",
    "zte",
    "misc",
];

/// Firmware file entry.
#[derive(Debug, Clone)]
pub struct FirmwareFile {
    pub path: PathBuf,
    pub size: u64,
    pub vendor: String, // top-level dir under firmware root
    pub name: String,   // filename
}

/// Scan firmware root.
pub fn scan(root: &Path, max: usize) -> Vec<FirmwareFile> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(root) else {
        return out;
    };
    for vendor_e in rd.flatten() {
        if out.len() >= max {
            break;
        }
        let vp = vendor_e.path();
        if !vp.is_dir() {
            // root-level files get vendor "(root)"
            let name = vendor_e.file_name().to_string_lossy().into_owned();
            let size = vendor_e.metadata().map(|m| m.len()).unwrap_or(0);
            out.push(FirmwareFile {
                path: vp,
                size,
                vendor: "(root)".into(),
                name,
            });
            continue;
        }
        let vendor = vendor_e.file_name().to_string_lossy().into_owned();
        // recurse 1 level (some vendors nest: intel/avs)
        let mut stack = vec![(vp.clone(), vendor.clone())];
        while let Some((dir, vend)) = stack.pop() {
            let Ok(dr) = std::fs::read_dir(&dir) else {
                continue;
            };
            for e in dr.flatten() {
                let p = e.path();
                if p.is_dir() {
                    if vend.matches('/').count() < 1 {
                        let sub = format!("{vend}/{}", e.file_name().to_string_lossy());
                        stack.push((p, sub));
                    }
                } else {
                    let name = e.file_name().to_string_lossy().into_owned();
                    let size = e.metadata().map(|m| m.len()).unwrap_or(0);
                    out.push(FirmwareFile {
                        path: p,
                        size,
                        vendor: vend.clone(),
                        name,
                    });
                    if out.len() >= max {
                        break;
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

/// Vendor summary: count + total bytes.
pub fn vendor_summary(files: &[FirmwareFile]) -> BTreeMap<String, (usize, u64)> {
    let mut m: BTreeMap<String, (usize, u64)> = BTreeMap::new();
    for f in files {
        let e = m.entry(f.vendor.clone()).or_default();
        e.0 += 1;
        e.1 += f.size;
    }
    m
}

/// Required firmware for common drivers (name → firmware pattern).
pub const DRIVER_FW: &[(&str, &str)] = &[
    ("iwlwifi", "iwlwifi-"),
    ("ath9k", "ath9k-"),
    ("ath10k", "ath10k-"),
    ("rtw88", "rtw88-"),
    ("rtl8xxxu", "rtl8xxxu-"),
    ("brcmfmac", "brcm/"),
    ("bnxt_en", "bnxt_"),
    ("cxgb4", "cxgb4/"),
    ("qed", "qed/"),
    ("mlx5_core", "mlx5/"),
    ("amdgpu", "amdgpu/"),
    ("i915", "i915/"),
    ("nouveau", "nouveau/"),
];

/// Check if driver firmware exists.
pub fn driver_fw_present(files: &[FirmwareFile], driver: &str) -> bool {
    let pat = DRIVER_FW
        .iter()
        .find(|(d, _)| *d == driver)
        .map(|(_, p)| *p);
    match pat {
        Some(p) => files.iter().any(|f| f.path.to_string_lossy().contains(p)),
        None => false,
    }
}

/// Missing driver firmware report.
pub fn missing_drivers(files: &[FirmwareFile]) -> Vec<String> {
    DRIVER_FW
        .iter()
        .filter(|(_d, p)| !files.iter().any(|f| f.path.to_string_lossy().contains(p)))
        .map(|(d, _)| d.to_string())
        .collect()
}

/// Total size.
pub fn total_size(files: &[FirmwareFile]) -> u64 {
    files.iter().map(|f| f.size).sum()
}

/// Firmware dirs on this system.
pub fn firmware_dirs() -> Vec<PathBuf> {
    ["/lib/firmware", "/usr/lib/firmware"]
        .iter()
        .map(PathBuf::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn mk_fw() -> PathBuf {
        let d = std::env::temp_dir().join(format!("sigmaos-fw-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("intel")).unwrap();
        fs::create_dir_all(d.join("amdgpu")).unwrap();
        fs::write(
            d.join("intel/iwlwifi-9000-pu-b0-jf-b0-46.ucode"),
            vec![0u8; 100],
        )
        .unwrap();
        fs::write(d.join("amdgpu/gpu_info.bin"), vec![0u8; 200]).unwrap();
        fs::write(d.join("random.bin"), vec![0u8; 50]).unwrap();
        d
    }

    #[test]
    fn scan_firmware_tree() {
        let d = mk_fw();
        let files = scan(&d, 100);
        assert_eq!(files.len(), 3);
        let intel: Vec<_> = files.iter().filter(|f| f.vendor == "intel").collect();
        assert_eq!(intel.len(), 1);
        assert_eq!(intel[0].size, 100);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn driver_presence() {
        let d = mk_fw();
        let files = scan(&d, 100);
        assert!(driver_fw_present(&files, "iwlwifi"));
        assert!(!driver_fw_present(&files, "ath10k"));
        let missing = missing_drivers(&files);
        assert!(missing.contains(&"ath10k".to_string()));
        let _ = fs::remove_dir_all(&d);
    }
}
