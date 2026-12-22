// يمسك مستوى المايك في ويندوز على 100: برامج المكالمات تنزّله لحالها لما يعلى الصوت، فنرجّعه بنفس اللحظة.
use crate::voice::active;
use std::ffi::c_void;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

enum M {
    Look,
    Quit,
}
/// ويندوز يقول لنا أول ما يتغير المستوى
#[windows_core::implement(IAudioEndpointVolumeCallback)]
struct Bell(Sender<M>);
impl IAudioEndpointVolumeCallback_Impl for Bell_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        let _ = self.0.send(M::Look);
        Ok(())
    }
}

struct Line {
    id: String,
    vol: IAudioEndpointVolume,
    bell: IAudioEndpointVolumeCallback,
}
impl Line {
    unsafe fn open(d: &IMMDevice, id: String, tx: &Sender<M>) -> windows::core::Result<Line> {
        let vol: IAudioEndpointVolume = d.Activate(CLSCTX_ALL, None)?;
        let bell: IAudioEndpointVolumeCallback = Bell(tx.clone()).into();
        vol.RegisterControlChangeNotify(&bell)?;
        Ok(Line { id, vol, bell })
    }
    /// نزل عن 100؟ يرجع. صح لو رجّعناه
    unsafe fn fix(&self) -> bool {
        self.vol.GetMasterVolumeLevelScalar().is_ok_and(|v| v < 0.995) && self.vol.SetMasterVolumeLevelScalar(1.0, std::ptr::null()).is_ok()
    }
}
impl Drop for Line {
    fn drop(&mut self) {
        unsafe {
            let _ = self.vol.UnregisterControlChangeNotify(&self.bell);
        }
    }
}
unsafe fn id_of(d: &IMMDevice) -> String {
    let Ok(p) = d.GetId() else { return String::new() };
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as *const c_void));
    s
}

/// شغال طول ما هو موجود. وقت ينشال يبقى المستوى مثل ما هو
pub struct Hold(Sender<M>);
impl Hold {
    /// أسماء قنوات التسجيل في المكسر
    pub fn start(names: &'static [&'static str]) -> Hold {
        Hold::on(move |en| names.iter().filter_map(|n| unsafe { active(en, eCapture, n) }).collect())
    }
    fn on(find: impl Fn(&IMMDeviceEnumerator) -> Vec<IMMDevice> + Send + 'static) -> Hold {
        let (tx, rx) = channel();
        let me = tx.clone();
        let _ = std::thread::Builder::new().name("level".into()).spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return };
            let mut lines: Vec<Line> = vec![];
            let mut seek = Instant::now();
            // لو فيه برنامج ثاني يعاند ويرجّعه كل مرة، ما ندخل معه في سباق
            let (mut since, mut n) = (Instant::now(), 0);
            loop {
                if Instant::now() >= seek {
                    // المكسر ممكن ينفصل ويرجع بقناة جديدة
                    seek = Instant::now() + Duration::from_secs(3);
                    let now: Vec<(IMMDevice, String)> = find(&en).into_iter().map(|d| { let id = id_of(&d); (d, id) }).collect();
                    lines.retain(|l| now.iter().any(|d| d.1 == l.id));
                    for (d, id) in now {
                        if !lines.iter().any(|l| l.id == id) {
                            lines.extend(Line::open(&d, id, &me).ok());
                        }
                    }
                }
                let mut fixed = false;
                for l in &lines {
                    fixed |= l.fix();
                }
                if since.elapsed() > Duration::from_secs(1) {
                    (since, n) = (Instant::now(), 0);
                }
                n += fixed as u32;
                if n > 20 {
                    std::thread::sleep(Duration::from_millis(500));
                }
                match rx.recv_timeout(seek.saturating_duration_since(Instant::now())) {
                    Ok(M::Quit) | Err(RecvTimeoutError::Disconnected) => return,
                    Ok(M::Look) | Err(RecvTimeoutError::Timeout) => {}
                }
                // كل الأخبار اللي تجمعت تكفيها نظرة وحدة
                while let Ok(m) = rx.try_recv() {
                    if matches!(m, M::Quit) {
                        return;
                    }
                }
            }
        });
        Hold(tx)
    }
}
impl Drop for Hold {
    fn drop(&mut self) {
        let _ = self.0.send(M::Quit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// على قناة تسجيل حقيقية يختارها المطور بالاسم: XLR_LINE="..." cargo test held_at_100 -- --ignored --nocapture
    #[test]
    #[ignore]
    fn held_at_100() {
        use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
        let want = std::env::var("XLR_LINE").unwrap();
        unsafe fn find(en: &IMMDeviceEnumerator, want: &str) -> Vec<IMMDevice> {
            let c = en.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE).unwrap();
            (0..c.GetCount().unwrap()).filter_map(|i| c.Item(i).ok()).filter(|d| d.OpenPropertyStore(STGM_READ).and_then(|s| s.GetValue(&PKEY_Device_FriendlyName)).is_ok_and(|n| n.to_string().contains(want))).collect()
        }
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
            let d = find(&en, &want).remove(0);
            let vol: IAudioEndpointVolume = d.Activate(CLSCTX_ALL, None).unwrap();
            let was = vol.GetMasterVolumeLevelScalar().unwrap();
            let w = want.clone();
            let h = Hold::on(move |en| find(en, &w));
            std::thread::sleep(Duration::from_millis(600));
            // كل مرة ينزّله أحد يرجع خلال لحظات، ولو نزّله ورا بعض
            for v in [0.4, 0.95, 0.0, 0.7, 0.2] {
                let t = Instant::now();
                vol.SetMasterVolumeLevelScalar(v, std::ptr::null()).unwrap();
                while vol.GetMasterVolumeLevelScalar().unwrap() < 0.995 {
                    assert!(t.elapsed() < Duration::from_millis(500), "{v}");
                    std::thread::sleep(Duration::from_millis(1));
                }
                println!("{v} -> 1.0 in {:?}", t.elapsed());
            }
            // انطفى الخيار: اللي يحطه الشخص يبقى
            drop(h);
            std::thread::sleep(Duration::from_millis(200));
            vol.SetMasterVolumeLevelScalar(0.6, std::ptr::null()).unwrap();
            std::thread::sleep(Duration::from_millis(500));
            let left = vol.GetMasterVolumeLevelScalar().unwrap();
            vol.SetMasterVolumeLevelScalar(was, std::ptr::null()).unwrap();
            assert!((left - 0.6).abs() < 0.02, "{left}");
        }
    }
}
