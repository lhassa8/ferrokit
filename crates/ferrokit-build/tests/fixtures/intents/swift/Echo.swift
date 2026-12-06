import Foundation

@_silgen_name("fixture_answer")
func fixtureAnswer(_ kind: UInt8, _ value: UnsafePointer<CChar>)

/// Runs the action Echo through the generated bridge, as an intent's
/// perform() does, and hands the answer to Rust.
@_cdecl("fixture_run_echo")
public func fixtureRunEcho() {
    Task.detached {
        let (kind, value) = await ferrokitRun("Echo", [("q", "hi there")])
        value.withCString { fixtureAnswer(kind, $0) }
    }
}
