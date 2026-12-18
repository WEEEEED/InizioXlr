# WEEEEDXlr

A controller app for the GoXLR and GoXLR Mini, made to replace the official GoXLR App.

- Rust (tao + wry on WebView2), the interface is `ui/` and is built into the exe.
- Talks to the mixer through the official TC-Helicon driver (`src/tusb.rs`, `src/goxlr.rs`), so the official
  GoXLR App must be installed for its driver. On first start it takes the settings of the official app's last profile.
- Voice changer: Signalsmith Stretch (MIT, `native/`), played through the mixer's Sample channel.

Build on Windows with the MSVC toolchain:

```
powershell -ExecutionPolicy Bypass -File build.ps1
```

The exe is `target\release\weeeedxlr.exe`. `build.ps1` keeps your own folder paths out of the exe.
