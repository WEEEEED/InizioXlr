// طبقة الدرايفر: نحمّل مكتبة TC-Helicon (goxlr_audioapi_x64.dll) ونكلم الجهاز عن طريقها
use std::sync::OnceLock;
use windows::core::{HSTRING, PCSTR};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

pub const PID_FULL: i32 = 0x8fe0;
pub const PID_MINI: i32 = 0x8fe4;

#[repr(C)]
pub struct Props {
    pub vid: i32,
    pub pid: i32,
    pub rev: i32,
    pub serial: [u16; 128],
    pub maker: [u16; 128],
    pub model: [u16; 128],
    pub x: i32,
    pub xs: [u16; 128],
    pad: [u8; 4096],
}

type FnCount = unsafe extern "C" fn() -> u32;
type FnOpen = unsafe extern "C" fn(u32, *mut u32) -> u32;
type FnClose = unsafe extern "C" fn(u32) -> u32;
type FnId = unsafe extern "C" fn(u32, *mut u16, u32) -> u32;
type FnProps = unsafe extern "C" fn(u32, *mut Props) -> u32;
type FnOut = unsafe extern "C" fn(u32, u32, u32, u32, u32, u16, u16, *const u8, *mut u8, u32) -> u32;
type FnIn = unsafe extern "C" fn(u32, u32, u32, u32, u32, u16, u16, *mut u8, *mut u8, u32) -> u32;
type FnReg = unsafe extern "C" fn(u32, u32, HANDLE, u32) -> u32;
type FnRead = unsafe extern "C" fn(u32, *mut u32, *mut u8, u32, *mut u32) -> u32;
type FnStatus = unsafe extern "C" fn(u32) -> *const i8;
type FnDrv = unsafe extern "C" fn(*mut u32) -> u32;

pub struct Api {
    enumerate: FnCount,
    count: FnCount,
    open: FnOpen,
    close: FnClose,
    id: FnId,
    props: FnProps,
    out: FnOut,
    inp: FnIn,
    reg: FnReg,
    read: FnRead,
    status: FnStatus,
    drv: Option<FnDrv>,
}
unsafe impl Sync for Api {}
unsafe impl Send for Api {}

pub struct Found {
    pub idx: u32,
    pub id: String,
    pub pid: i32,
    pub model: String,
}

fn dll_path() -> String {
    let k = winreg::RegKey::predef(winreg::enums::HKEY_CLASSES_ROOT);
    if let Ok(s) = k.open_subkey("CLSID\\{024D0372-641F-4B7B-8140-F4DFE458C982}\\InprocServer32") {
        if let Ok(p) = s.get_value::<String, _>("") {
            if std::path::Path::new(&p).exists() {
                return p;
            }
        }
    }
    "C:\\Program Files\\TC-Helicon\\GoXLR_Audio_Driver\\W10_x64\\goxlr_audioapi_x64.dll".into()
}

pub fn api() -> Result<&'static Api, String> {
    // ما نحفظ إلا النجاح: اللي يثبّت التعريف والبرنامج مفتوح يشتغل معه على طول
    static A: OnceLock<Api> = OnceLock::new();
    if let Some(a) = A.get() {
        return Ok(a);
    }
    let a = load()?;
    Ok(A.get_or_init(|| a))
}

fn load() -> Result<Api, String> {
    unsafe {
        let h = LoadLibraryW(&HSTRING::from(dll_path())).map_err(|_| "driver".to_string())?;
        macro_rules! f {
            ($n:literal) => {
                std::mem::transmute(GetProcAddress(h, PCSTR(concat!($n, "\0").as_ptr())).ok_or_else(|| format!("missing {}", $n))?)
            };
        }
        let drv = GetProcAddress(h, PCSTR(b"TUSBAUDIO_GetDriverInfo\0".as_ptr())).map(|p| std::mem::transmute::<_, FnDrv>(p));
        let a = Api {
            enumerate: f!("TUSBAUDIO_EnumerateDevices"),
            count: f!("TUSBAUDIO_GetDeviceCount"),
            open: f!("TUSBAUDIO_OpenDeviceByIndex"),
            close: f!("TUSBAUDIO_CloseDevice"),
            id: f!("TUSBAUDIO_GetDeviceInstanceIdString"),
            props: f!("TUSBAUDIO_GetDeviceProperties"),
            out: f!("TUSBAUDIO_ClassVendorRequestOut"),
            inp: f!("TUSBAUDIO_ClassVendorRequestIn"),
            reg: f!("TUSBAUDIO_RegisterDeviceNotification"),
            read: f!("TUSBAUDIO_ReadDeviceNotification"),
            status: f!("TUSBAUDIO_StatusCodeStringA"),
            drv,
        };
        (a.enumerate)();
        Ok(a)
    }
}

fn wide(b: &[u16]) -> String {
    let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf16_lossy(&b[..n])
}

impl Api {
    pub fn err(&self, code: u32) -> String {
        unsafe {
            let p = (self.status)(code);
            if p.is_null() {
                return format!("0x{code:08x}");
            }
            std::ffi::CStr::from_ptr(p).to_string_lossy().to_string()
        }
    }
    pub fn driver_version(&self) -> String {
        let Some(f) = self.drv else { return String::new() };
        let mut b = [0u32; 32];
        if unsafe { f(b.as_mut_ptr()) } != 0 {
            return String::new();
        }
        format!("{}.{}.{}", b[2], b[3], b[4])
    }
    pub fn devices(&self) -> Vec<Found> {
        let mut v = vec![];
        unsafe {
            (self.enumerate)();
            let n = (self.count)();
            for i in 0..n {
                let mut h = 0u32;
                if (self.open)(i, &mut h) != 0 {
                    continue;
                }
                let mut p: Box<Props> = Box::new(std::mem::zeroed());
                let pid = if (self.props)(h, &mut *p) == 0 { p.pid } else { 0 };
                let model = wide(&p.model);
                if let Ok(id) = self.id(h) {
                    v.push(Found { idx: i, id, pid, model });
                }
                (self.close)(h);
            }
        }
        v
    }
    pub fn open(&self, idx: u32) -> Result<u32, String> {
        let mut h = 0u32;
        let r = unsafe { (self.open)(idx, &mut h) };
        if r != 0 {
            return Err(self.err(r));
        }
        Ok(h)
    }
    pub fn close(&self, h: u32) {
        unsafe {
            (self.close)(h);
        }
    }
    pub fn id(&self, h: u32) -> Result<String, String> {
        let mut b = [0u16; 512];
        let r = unsafe { (self.id)(h, b.as_mut_ptr(), 256) };
        if r != 0 {
            return Err(self.err(r));
        }
        Ok(wide(&b))
    }
    pub fn send(&self, h: u32, req: u8, data: &[u8]) -> Result<(), String> {
        let mut bw = [0u8; 64];
        let r = unsafe { (self.out)(h, 1, 0, req as u32, 0, 0, data.len() as u16, data.as_ptr(), bw.as_mut_ptr(), 64) };
        if r != 0 {
            return Err(self.err(r));
        }
        Ok(())
    }
    pub fn recv(&self, h: u32, req: u8, len: usize) -> Result<Vec<u8>, String> {
        let mut buf = vec![0u8; len + 64];
        let mut b2 = [0u8; 64];
        let r = unsafe { (self.inp)(h, 1, 0, req as u32, 0, 0, len as u16, buf.as_mut_ptr(), b2.as_mut_ptr(), 64) };
        if r != 0 {
            return Err(self.err(r));
        }
        let n = u32::from_le_bytes([b2[0], b2[1], b2[2], b2[3]]) as usize;
        buf.truncate(n.min(len));
        Ok(buf)
    }
    pub fn register(&self, h: u32, ev: HANDLE) -> u32 {
        unsafe { (self.reg)(h, u32::MAX, ev, 0) }
    }
    /// رسالة وحدة من طابور التنبيهات، None لما يخلص الطابور
    pub fn note(&self, h: u32, buf: &mut [u8]) -> Option<Vec<u8>> {
        let mut kind = 0u32;
        let mut n = 0u32;
        let r = unsafe { (self.read)(h, &mut kind, buf.as_mut_ptr(), buf.len() as u32, &mut n) };
        if r != 0 {
            return None;
        }
        Some(buf[..(n as usize).min(buf.len())].to_vec())
    }
}
