//! Avisa quando o Windows vai desligar, sair da conta ou trocar este programa por outra versão, que fecha
//! os programas sem esperar.

/// Chama `then` nessa hora. O Windows espera ela terminar, por poucos segundos.
#[cfg(windows)]
pub fn on_end(then: impl Fn() + Send + 'static) {
    use std::{cell::RefCell, thread};
    use windows::{
        Win32::{
            Foundation::{HWND, LPARAM, LRESULT, WPARAM},
            System::LibraryLoader::GetModuleHandleW,
            UI::WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, MSG,
                RegisterClassW, WINDOW_EX_STYLE, WM_ENDSESSION, WNDCLASSW, WS_POPUP,
            },
        },
        core::w,
    };

    thread_local! {
        static THEN: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
    }

    extern "system" fn handle(window: HWND, message: u32, wide: WPARAM, long: LPARAM) -> LRESULT {
        // Zero: alguém cancelou o desligamento.
        if message == WM_ENDSESSION && wide.0 != 0 {
            THEN.with_borrow(|then| {
                if let Some(then) = then {
                    then();
                }
            });
            return LRESULT(0);
        }
        // SAFETY: repassa o que o Windows mandou.
        unsafe { DefWindowProcW(window, message, wide, long) }
    }

    thread::spawn(move || {
        THEN.set(Some(Box::new(then)));
        // SAFETY: a classe e a janela, que nunca aparece, são desta linha, que atende os avisos até o fim.
        // Uma janela só de mensagens não recebe este aviso.
        let result = unsafe {
            GetModuleHandleW(None).and_then(|module| {
                let class = WNDCLASSW {
                    lpfnWndProc: Some(handle),
                    hInstance: module.into(),
                    lpszClassName: w!("SmothRunVoiceFimDaSessao"),
                    ..Default::default()
                };
                RegisterClassW(&class);
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    class.lpszClassName,
                    w!("Smoth RunVoice"),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    None,
                    None,
                    Some(module.into()),
                    None,
                )
            })
        };
        if let Err(error) = result {
            tracing::warn!("sem o aviso de desligar: {error}");
            return;
        }
        let mut message = MSG::default();
        // SAFETY: a mensagem é desta linha.
        unsafe {
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                DispatchMessageW(&message);
            }
        }
    });
}

#[cfg(not(windows))]
pub fn on_end(_: impl Fn() + Send + 'static) {}
