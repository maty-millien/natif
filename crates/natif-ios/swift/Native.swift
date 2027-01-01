import Foundation

public typealias Stop = () -> Void

private struct Nothing: Decodable {
    init(from decoder: Decoder) {}
}

private struct Problem: LocalizedError {
    let errorDescription: String?
}

@objc(NatifNative)
public final class Native: NSObject {
    public static let shared = Native()
    private var functions: [String: @MainActor (Data) async throws -> String] = [:]
    private var sources: [String: @MainActor (Data, @escaping (Bool, String) -> Void) throws -> Stop] = [:]
    private var stops: [Int: Stop] = [:]

    public func function<Input: Decodable, Output>(
        _ name: String, _ action: @escaping @MainActor (Input) async throws -> Output
    ) {
        check(name, isNew: functions[name] == nil)
        functions[name] = { try encode(try await action(try JSONDecoder().decode(Input.self, from: $0))) }
    }

    public func function<Output>(_ name: String, _ action: @escaping @MainActor () async throws -> Output) {
        function(name) { (_: Nothing) in try await action() }
    }

    public func events<Input: Decodable, Event>(
        _ name: String, _ start: @escaping @MainActor (Input, @escaping (Event) -> Void) throws -> Stop
    ) {
        check(name, isNew: sources[name] == nil)
        sources[name] = { input, send in
            try start(try JSONDecoder().decode(Input.self, from: input)) { event in
                let result = Result { try encode(event) }
                DispatchQueue.main.async {
                    switch result {
                    case .success(let text): send(true, text)
                    case .failure(let error): send(false, error.localizedDescription)
                    }
                }
            }
        }
    }

    public func events<Event>(
        _ name: String, _ start: @escaping @MainActor (@escaping (Event) -> Void) throws -> Stop
    ) {
        events(name) { (_: Nothing, send) in try start(send) }
    }

    private func check(_ name: String, isNew: Bool) {
        if !isNew { fatalError("Two native functions or events are named \(name)") }
    }

    @MainActor @objc(call:input:done:)
    static func call(_ name: String, input: String, done: @escaping (Bool, String) -> Void) {
        Task { @MainActor in
            do {
                guard let function = shared.functions[name] else { throw missing(name) }
                done(true, try await function(Data(input.utf8)))
            } catch {
                done(false, error.localizedDescription)
            }
        }
    }

    @MainActor @objc(listen:name:input:send:)
    static func listen(_ id: Int, name: String, input: String, send: @escaping (Bool, String) -> Void) {
        do {
            guard let source = shared.sources[name] else { throw missing(name) }
            shared.stops[id] = try source(Data(input.utf8), send)
        } catch {
            send(false, error.localizedDescription)
        }
    }

    @MainActor @objc(stop:)
    static func stop(_ id: Int) {
        shared.stops.removeValue(forKey: id)?()
    }

    private static func missing(_ name: String) -> Problem {
        Problem(errorDescription: "No native function or event is named \(name)")
    }
}

private func encode<Value>(_ value: Value) throws -> String {
    if value is Void { return "null" }
    guard let encodable = value as? Encodable, let data = try? JSONEncoder().encode(encodable) else {
        throw Problem(errorDescription: "The native value \(value) cannot be written in JSON")
    }
    return String(decoding: data, as: UTF8.self)
}
