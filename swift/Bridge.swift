// Shared plumbing for the C functions Rust calls. Each feature lives in its own file.
import Foundation

/// A string Rust owns until it calls `bridge_free`.
func rustString(_ string: String) -> UnsafeMutablePointer<CChar> {
    strdup(string)!
}

func swiftString(_ pointer: UnsafePointer<CChar>) -> String {
    String(cString: pointer)
}

/// Rust calls from its own threads, never from Swift's, so waiting here can't starve Swift's pool.
func blocking<T: Sendable>(_ work: @escaping @Sendable () async -> T) -> T {
    let done = DispatchSemaphore(value: 0)
    let box = Box<T>()
    Task.detached {
        box.value = await work()
        done.signal()
    }
    done.wait()
    return box.value!
}

private final class Box<T>: @unchecked Sendable {
    var value: T?
}

@_cdecl("bridge_free")
public func bridgeFree(_ pointer: UnsafeMutablePointer<CChar>?) {
    free(pointer)
}
