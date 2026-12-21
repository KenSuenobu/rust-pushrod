// title: Open a URL
// summary: Opens a web page in the system's browser.
// use: pushrod_widgets::alert::AlertExt
// use: pushrod_widgets::alert::AlertKind
let url = "https://example.com";

#[cfg(target_os = "windows")]
let opened = std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn();
#[cfg(target_os = "macos")]
let opened = std::process::Command::new("open").arg(url).spawn();
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
let opened = std::process::Command::new("xdg-open").arg(url).spawn();

if let Err(error) = opened {
    let message = format!("{url}: {error}");

    ui.alert(AlertKind::Error, "Could not open the page", &message, &["OK"], 0, |_, _, _| {});
}
