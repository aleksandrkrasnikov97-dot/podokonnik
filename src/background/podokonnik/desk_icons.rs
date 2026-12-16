//! Подоконник 6.1.4: где на рабочем столе лежат значки (папки, ярлыки) — чтобы виджеты их не закрывали.
//! Как в статье Раймонда Чена «Manipulating the positions of desktop icons»: окно рабочего стола
//! Проводника → IFolderView → координаты каждого значка и шаг сетки значков. Только чтение.

use slu_utils::windows::Com;
use windows::Win32::{
    Foundation::{HWND, POINT},
    Graphics::Gdi::ClientToScreen,
    System::{
        Com::{CoTaskMemFree, IServiceProvider},
        Variant::VARIANT,
    },
    UI::{
        Shell::{
            CSIDL_DESKTOP, Common::ITEMIDLIST, IEnumIDList, IFolderView, IShellBrowser,
            IShellWindows, SID_STopLevelBrowser, SVGIO_ALLVIEW, SWC_DESKTOP, SWFO_NEEDDISPATCH,
            ShellWindows,
        },
        WindowsAndMessaging::{FindWindowExW, IsWindowVisible},
    },
};
use windows::core::{Interface, w};

/// прямоугольники значков рабочего стола в экранных пикселях: (x, y, ширина, высота)
pub fn icon_rects() -> Vec<(i32, i32, i32, i32)> {
    let res: windows::core::Result<Vec<(i32, i32, i32, i32)>> = Com::run_with_context(|| unsafe {
        let shell_windows: IShellWindows = Com::create_instance(&ShellWindows)?;
        let mut hwnd = 0;
        let desktop = shell_windows.FindWindowSW(
            &VARIANT::from(CSIDL_DESKTOP as i32),
            &VARIANT::default(),
            SWC_DESKTOP,
            &mut hwnd,
            SWFO_NEEDDISPATCH,
        )?;
        let provider: IServiceProvider = desktop.cast()?;
        let browser: IShellBrowser = provider.QueryService(&SID_STopLevelBrowser)?;
        let view = browser.QueryActiveShellView()?;
        let folder: IFolderView = view.cast()?;

        // координаты значков — в клиентской области списка значков (SysListView32 внутри SHELLDLL_DefView)
        let defview: HWND = view.GetWindow()?;
        let list = FindWindowExW(Some(defview), None, w!("SysListView32"), None).unwrap_or(defview);
        // значки рабочего стола скрыты («Вид → Показывать значки») — обходить нечего
        if !IsWindowVisible(list).as_bool() {
            return Ok(Vec::new());
        }
        let mut origin = POINT::default();
        let _ = ClientToScreen(list, &mut origin);

        let mut spacing = POINT::default();
        folder.GetSpacing(&mut spacing)?;
        if spacing.x <= 0 || spacing.y <= 0 {
            spacing = POINT { x: 76, y: 100 };
        }

        let items: IEnumIDList = folder.Items(SVGIO_ALLVIEW)?;
        let mut out = Vec::new();
        loop {
            let mut pidl = [std::ptr::null_mut::<ITEMIDLIST>(); 1];
            let mut fetched = 0u32;
            if items.Next(&mut pidl, Some(&mut fetched)).is_err() || fetched == 0 {
                break;
            }
            if let Ok(p) = folder.GetItemPosition(pidl[0]) {
                out.push((origin.x + p.x, origin.y + p.y, spacing.x, spacing.y));
            }
            CoTaskMemFree(Some(pidl[0] as *const _));
            if out.len() > 2000 {
                break;
            }
        }
        Ok(out)
    });
    res.unwrap_or_else(|e| {
        log::debug!("desktop icons: {e}");
        Vec::new()
    })
}
