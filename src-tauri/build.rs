fn main() {
    let mut windows = tauri_build::WindowsAttributes::new();
    // The Kakao launcher starts the game as administrator, and Windows hides the keys pressed in an
    // administrator's window from programs running with normal rights. The released app asks for the
    // same rights (a UAC prompt at each start) so F2 and F3 reach it. Debug builds keep the default
    // manifest, so `tauri dev` and the tests still run from a normal terminal; to try the keys in the
    // game with a debug build, start `npm run tauri dev` from a terminal run as administrator.
    if std::env::var("PROFILE").as_deref() == Ok("release") {
        windows = windows.app_manifest(include_str!("admin.manifest"));
    }
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
        .expect("failed to run tauri-build");
}
