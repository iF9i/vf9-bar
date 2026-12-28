//! What a drive tells about itself to anybody who asks: how warm it is, and whether it warns of something. No rights are needed,
//! and a drive that has gone to sleep is left alone.
use smooth_core::hardware::{self, Heat};
use windows::core::*;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::Power::GetDevicePowerState;
use windows::Win32::System::IO::DeviceIoControl;

/// Without any rights, which does not wake it up.
fn open(path: &str) -> Option<Owned<HANDLE>> {
    unsafe { CreateFileW(&HSTRING::from(path), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok().map(|h| Owned::new(h)) }
}
/// Ask for something of a fixed size.
pub(crate) fn ask<T: Default>(path: &str, code: u32) -> Option<T> {
    let (h, mut out, mut n) = (open(path)?, T::default(), 0u32);
    unsafe { DeviceIoControl(*h, code, None, 0, Some(&mut out as *mut T as _), size_of::<T>() as u32, Some(&mut n), None) }.ok().map(|_| out)
}
/// Ask with a question; `room` is how much the answer may take.
fn answer(h: &Owned<HANDLE>, code: u32, question: &[u32], room: usize) -> Option<Vec<u8>> {
    let (mut out, mut n) = (vec![0u8; room], 0u32);
    let q = (!question.is_empty()).then_some(question.as_ptr() as _);
    unsafe { DeviceIoControl(**h, code, q, size_of_val(question) as u32, Some(out.as_mut_ptr() as _), room as u32, Some(&mut n), None).ok()? };
    out.truncate(n as usize);
    Some(out)
}

fn physical(n: u32) -> Option<Owned<HANDLE>> {
    let h = open(&format!(r"\\.\PhysicalDrive{n}"))?;
    let mut on = BOOL(1);
    // One that cannot say whether it sleeps does not sleep.
    let known = unsafe { GetDevicePowerState(*h, &mut on) }.as_bool();
    (!known || on.as_bool()).then_some(h)
}
/// The numbers of the drives a letter is on. A volume can lie on several.
pub(crate) fn under(letter: char) -> Vec<u32> {
    let extents = || {
        // The number of parts, then 24 bytes for each, which begin with the number of the drive.
        let b = answer(&open(&format!(r"\\.\{letter}:"))?, IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, &[], 8 + 24 * 32)?;
        let mut v: Vec<u32> = b.get(8..)?.as_chunks::<24>().0.iter().map(|e| u32::from_le_bytes([e[0], e[1], e[2], e[3]])).collect();
        v.sort_unstable();
        v.dedup();
        Some(v)
    };
    extents().unwrap_or_default()
}
/// Windows can number the same drive differently after a restart. Some drivers only give a random GUID.
pub(crate) fn id(n: u32) -> String {
    let random = STORAGE_DEVICE_FLAGS_RANDOM_DEVICEGUID_REASON_CONFLICT | STORAGE_DEVICE_FLAGS_RANDOM_DEVICEGUID_REASON_NOHWID;
    let number: Option<STORAGE_DEVICE_NUMBER_EX> = ask(&format!(r"\\.\PhysicalDrive{n}"), IOCTL_STORAGE_GET_DEVICE_NUMBER_EX);
    match number {
        Some(d) if d.Flags & random == 0 && d.DeviceGuid != GUID::default() => format!("{:?}", d.DeviceGuid),
        _ => n.to_string(),
    }
}
pub fn heat(n: u32) -> Option<Heat> {
    hardware::drive_heat(&answer(&physical(n)?, IOCTL_STORAGE_QUERY_PROPERTY, &[StorageDeviceTemperatureProperty.0 as u32, 0, 0], 512)?)
}
/// What it warns about, 0 being nothing. NVMe drives have a log for that, SATA drives a forecast.
pub fn trouble(n: u32) -> Option<u8> {
    const LOG: u32 = 512;
    const HEALTH: u32 = 2;
    // The property and the kind of question, then what is asked of the drive: protocol, kind of data, which log, of the
    // whole drive, and where the answer goes.
    let question = [StorageDeviceProtocolSpecificProperty.0 as u32, 0, ProtocolTypeNvme.0 as u32, NVMeDataTypeLogPage.0 as u32, HEALTH, 0, 40, LOG, 0, 0, 0, 0];
    let h = physical(n)?;
    let log = answer(&h, IOCTL_STORAGE_QUERY_PROPERTY, &question, 48 + LOG as usize);
    log.and_then(|b| hardware::nvme_trouble(&b)).or_else(|| hardware::predicts_failure(&answer(&h, IOCTL_STORAGE_PREDICT_FAILURE, &[], 516)?))
}
