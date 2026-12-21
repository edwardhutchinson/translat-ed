import Carbon
import CoreGraphics

private nonisolated(unsafe) var onHotkey: (@convention(c) () -> Void)?

/// Registers a system-wide hotkey that calls `callback` on the main thread. Carbon's hotkeys,
/// unlike event taps, need no Accessibility permission. Call once, on the main thread. Returns
/// Carbon's status, 0 when it worked.
@_cdecl("bridge_register_hotkey")
public func bridgeRegisterHotkey(
    _ keyCode: UInt32,
    _ modifiers: UInt32,
    _ callback: @convention(c) @escaping () -> Void
) -> Int32 {
    onHotkey = callback
    var pressed = EventTypeSpec(
        eventClass: OSType(kEventClassKeyboard),
        eventKind: UInt32(kEventHotKeyPressed)
    )
    let installed = InstallEventHandler(
        GetApplicationEventTarget(),
        { _, _, _ in
            onHotkey?()
            return noErr
        },
        1, &pressed, nil, nil
    )
    guard installed == noErr else { return installed }
    var hotkey: EventHotKeyRef?
    let id = EventHotKeyID(signature: 0x7472_6564, id: 1)  // "tred"
    return RegisterEventHotKey(keyCode, modifiers, id, GetApplicationEventTarget(), 0, &hotkey)
}

@_cdecl("bridge_can_record_screen")
public func bridgeCanRecordScreen() -> Bool {
    CGPreflightScreenCaptureAccess()
}

/// Asks once for Screen Recording, which also lists the app in System Settings.
@_cdecl("bridge_ask_to_record_screen")
public func bridgeAskToRecordScreen() {
    _ = CGRequestScreenCaptureAccess()
}
