//! The WebView2 environment every Browser pane shares: wry's own, plus single sign-on with the Windows account
//! (AllowSingleSignOnUsingOSPrimaryAccount), which wry does not offer.

use std::path::Path;
use std::sync::mpsc;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2Environment, ICoreWebView2EnvironmentOptions,
};
use webview2_com::{wait_with_pump, CoreWebView2EnvironmentOptions, CreateCoreWebView2EnvironmentCompletedHandler};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{E_POINTER, E_UNEXPECTED};

pub fn create(data: &Path) -> Result<ICoreWebView2Environment, String> {
    let options = CoreWebView2EnvironmentOptions::default();
    let (tx, rx) = mpsc::channel();
    unsafe {
        // wry's defaults: no mini menu, no SmartScreen.
        options.set_additional_browser_arguments("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection".into());
        options.set_allow_single_sign_on_using_os_primary_account(true);
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            &HSTRING::from(data.as_os_str()),
            &ICoreWebView2EnvironmentOptions::from(options),
            &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |error, env| {
                let result = error.and_then(|_| env.ok_or_else(|| windows::core::Error::from(E_POINTER)));
                tx.send(result).map_err(|_| windows::core::Error::from(E_UNEXPECTED))
            })),
        )
        .map_err(|e| e.to_string())?;
    }
    wait_with_pump(rx).map_err(|e| e.to_string())?.map_err(|e| e.to_string())
}
