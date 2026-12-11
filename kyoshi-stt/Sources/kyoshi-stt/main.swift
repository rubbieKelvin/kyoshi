// Mic -> SpeechAnalyzer -> JSON lines. Controlled by JSON lines on stdin.
//
// stdin  (one JSON object per line):
//   {"cmd":"start"}  {"cmd":"pause"}  {"cmd":"stop"}  {"cmd":"permissions"}
// stdout (one JSON object per line):
//   {"type":"ready","locale":"en-US","version":1}
//   {"type":"status","state":"preparing|listening|paused|stopped"}
//   {"type":"segment","at_ms":<unix ms>,"start":<s>,"end":<s>,"text":"..."}
//   {"type":"partial","at_ms":<unix ms>,"start":<s>,"end":<s>,"text":"..."}
//   {"type":"permissions","microphone":"granted|denied|restricted|undetermined"}
//   {"type":"error","code":"mic_denied|locale_unsupported|assets_failed|engine_failed|bad_command","message":"...","fatal":bool}
// stderr: human-readable log.
//
// Flags: [--locale en-US] [--gate-db -45] [--hold-ms 400] [--wav out.wav]
//        [--file in.wav]  replay a file as one session, then exit
//        [--check]        print permissions and speech-model state and exit
//        [--request-mic]  ask macOS for microphone access, then print permissions
//        [--prepare]      download the speech model for the locale, then print permissions
//        [--list-locales] print supported locales and exit
import AVFoundation
import Foundation
import Speech

let protocolVersion = 1

func arg(_ name: String) -> String? {
    let a = CommandLine.arguments
    guard let i = a.firstIndex(of: name), i + 1 < a.count else { return nil }
    return a[i + 1]
}

func log(_ s: String) {
    FileHandle.standardError.write(Data((s + "\n").utf8))
}

let outLock = NSLock()

func emit(_ obj: [String: Any]) {
    guard let d = try? JSONSerialization.data(withJSONObject: obj, options: [.sortedKeys]) else { return }
    outLock.lock()
    FileHandle.standardOutput.write(d + Data("\n".utf8))
    outLock.unlock()
}

func fail(_ code: String, _ message: String, fatal: Bool = false) {
    log("error \(code): \(message)")
    emit(["type": "error", "code": code, "message": message, "fatal": fatal])
}

func micState() -> String {
    switch AVCaptureDevice.authorizationStatus(for: .audio) {
    case .authorized: return "granted"
    case .denied: return "denied"
    case .restricted: return "restricted"
    default: return "undetermined"
    }
}

func nowMs() -> Double { Date().timeIntervalSince1970 * 1000 }

let localeId = arg("--locale") ?? "en-US"
let gateDb = Float(arg("--gate-db") ?? "-45") ?? -45
let holdSec = (Double(arg("--hold-ms") ?? "400") ?? 400) / 1000
let wavPath = arg("--wav")
let inputFile = arg("--file")

if CommandLine.arguments.contains("--list-locales") {
    let supported = await SpeechTranscriber.supportedLocales.map { $0.identifier }.sorted()
    let installed = Set(await SpeechTranscriber.installedLocales.map { $0.identifier })

    for id in supported {
        print(id + (installed.contains(id) ? " (installed)" : ""))
    }
    exit(0)
}

let locale = Locale(identifier: localeId)

/// Whether the speech model for the locale can be used: installed, still to download, or not offered.
func speechState() async -> String {
    let want = locale.identifier(.bcp47)
    guard await SpeechTranscriber.supportedLocales.contains(where: { $0.identifier(.bcp47) == want }) else { return "unsupported" }
    let installed = await SpeechTranscriber.installedLocales.contains(where: { $0.identifier(.bcp47) == want })
    return installed ? "installed" : "not_installed"
}

func emitPermissions() async {
    emit(["type": "permissions", "microphone": micState(), "speech": await speechState(), "locale": localeId])
}

if CommandLine.arguments.contains("--check") {
    await emitPermissions()
    exit(0)
}

// Asks macOS for microphone access (a prompt the first time), then reports.
if CommandLine.arguments.contains("--request-mic") {
    if micState() == "undetermined" { _ = await AVCaptureDevice.requestAccess(for: .audio) }
    await emitPermissions()
    exit(0)
}

// Downloads the speech model for the locale if it is missing, then reports.
if CommandLine.arguments.contains("--prepare") {
    if await speechState() == "not_installed" {
        let transcriber = SpeechTranscriber(locale: locale, transcriptionOptions: [], reportingOptions: [], attributeOptions: [])
        do {
            if let req = try await AssetInventory.assetInstallationRequest(supporting: [transcriber]) {
                log("downloading speech assets for \(localeId)...")
                try await req.downloadAndInstall()
            }
        } catch {
            fail("assets_failed", "\(error)")
        }
    }
    await emitPermissions()
    exit(0)
}

final class Gate: @unchecked Sendable {
    let threshold: Float
    let hold: Double
    var lastLoud: Double = -1e9

    init(threshold: Float, hold: Double) {
        self.threshold = threshold
        self.hold = hold
    }

    // Zeroes quiet buffers in place; keeps the timeline intact.
    func apply(_ buf: AVAudioPCMBuffer, now: Double) {
        guard let ch = buf.floatChannelData else { return }
        let n = Int(buf.frameLength)
        var sum: Float = 0

        for i in 0..<n {
            sum += ch[0][i] * ch[0][i]
        }

        let db = 20 * log10(max((sum / Float(max(n, 1))).squareRoot(), 1e-9))

        if db > threshold { lastLoud = now }
        if now - lastLoud > hold {
            for c in 0..<Int(buf.format.channelCount) {
                memset(ch[c], 0, n * MemoryLayout<Float>.size)
            }
        }
    }
}

/// One analyzer session: from start to pause or stop. A new one is built for every start.
final class Session: @unchecked Sendable {
    let transcriber: SpeechTranscriber
    let analyzer: SpeechAnalyzer
    let targetFormat: AVAudioFormat
    let inputCont: AsyncStream<AnalyzerInput>.Continuation
    var resultsTask: Task<Void, Never>?
    let gate = Gate(threshold: gateDb, hold: holdSec)
    let startedAtMs: Double
    var engine: AVAudioEngine?

    init(transcriber: SpeechTranscriber, analyzer: SpeechAnalyzer, format: AVAudioFormat,
         cont: AsyncStream<AnalyzerInput>.Continuation) {
        self.transcriber = transcriber
        self.analyzer = analyzer
        self.targetFormat = format
        self.inputCont = cont
        self.startedAtMs = nowMs()
    }

    static func prepare() async -> (SpeechTranscriber, SpeechAnalyzer, AVAudioFormat, AsyncStream<AnalyzerInput>, AsyncStream<AnalyzerInput>.Continuation)? {
        guard await SpeechTranscriber.supportedLocales.contains(where: { $0.identifier(.bcp47) == locale.identifier(.bcp47) }) else {
            fail("locale_unsupported", "locale \(localeId) is not supported", fatal: true)
            return nil
        }

        let transcriber = SpeechTranscriber(
            locale: locale, transcriptionOptions: [], reportingOptions: [.volatileResults], attributeOptions: [.audioTimeRange])

        do {
            if let req = try await AssetInventory.assetInstallationRequest(supporting: [transcriber]) {
                emit(["type": "status", "state": "preparing"])
                log("downloading speech assets for \(localeId)...")
                try await req.downloadAndInstall()
            }
        } catch {
            fail("assets_failed", "\(error)")
            return nil
        }

        let analyzer = SpeechAnalyzer(modules: [transcriber])
        guard let format = await SpeechAnalyzer.bestAvailableAudioFormat(compatibleWith: [transcriber]) else {
            fail("engine_failed", "no compatible audio format", fatal: true)
            return nil
        }

        let (stream, cont) = AsyncStream<AnalyzerInput>.makeStream()
        return (transcriber, analyzer, format, stream, cont)
    }

    static func begin() async -> Session? {
        guard let (transcriber, analyzer, format, stream, cont) = await prepare() else { return nil }
        let session = Session(transcriber: transcriber, analyzer: analyzer, format: format, cont: cont)

        session.resultsTask = Task {
            do {
                var lastPartial = ""
                for try await r in transcriber.results {
                    let text = String(r.text.characters).trimmingCharacters(in: .whitespacesAndNewlines)

                    if text.isEmpty { continue }
                    if r.isFinal {
                        lastPartial = ""
                        emit([
                            "type": "segment",
                            "at_ms": Int(session.startedAtMs + r.range.start.seconds * 1000),
                            "start": r.range.start.seconds,
                            "end": r.range.end.seconds,
                            "text": text,
                        ])
                    } else if text != lastPartial {
                        lastPartial = text
                        emit([
                            "type": "partial",
                            "at_ms": Int(session.startedAtMs + r.range.start.seconds * 1000),
                            "start": r.range.start.seconds,
                            "end": r.range.end.seconds,
                            "text": text,
                        ])
                    }
                }
            } catch {
                fail("engine_failed", "results: \(error)")
            }
        }

        do {
            try await analyzer.start(inputSequence: stream)
        } catch {
            fail("engine_failed", "analyzer: \(error)")
            return nil
        }

        return session
    }

    func feeder(from inFormat: AVAudioFormat) -> ((AVAudioPCMBuffer, Double) -> Void)? {
        guard let converter = AVAudioConverter(from: inFormat, to: targetFormat) else {
            fail("engine_failed", "cannot convert \(inFormat) -> \(targetFormat)")
            return nil
        }
        let target = targetFormat
        let gate = self.gate
        let cont = inputCont

        return { buf, now in
            gate.apply(buf, now: now)

            let ratio = target.sampleRate / inFormat.sampleRate
            let cap = AVAudioFrameCount(Double(buf.frameLength) * ratio) + 64

            guard let out = AVAudioPCMBuffer(pcmFormat: target, frameCapacity: cap) else { return }

            var supplied = false
            var err: NSError?

            converter.convert(to: out, error: &err) { _, status in
                if supplied { status.pointee = .noDataNow; return nil }
                supplied = true
                status.pointee = .haveData
                return buf
            }

            if err == nil, out.frameLength > 0 {
                cont.yield(AnalyzerInput(buffer: out))
            }
        }
    }

    /// Starts the microphone. Returns false if the engine could not start.
    func listen() -> Bool {
        let engine = AVAudioEngine()
        let inFormat = engine.inputNode.outputFormat(forBus: 0)

        guard inFormat.sampleRate > 0, let feed = feeder(from: inFormat) else {
            fail("engine_failed", "no usable microphone input")
            return false
        }

        var wavFile: AVAudioFile?
        if let p = wavPath {
            wavFile = try? AVAudioFile(forWriting: URL(fileURLWithPath: p), settings: inFormat.settings)
        }

        let t0 = Date()
        engine.inputNode.installTap(onBus: 0, bufferSize: 2048, format: inFormat) { buf, _ in
            try? wavFile?.write(from: buf)
            feed(buf, Date().timeIntervalSince(t0))
        }

        engine.prepare()
        do {
            try engine.start()
        } catch {
            engine.inputNode.removeTap(onBus: 0)
            fail("engine_failed", "microphone: \(error)")
            return false
        }

        self.engine = engine
        return true
    }

    /// Stops the mic and waits for the analyzer to flush its last results.
    func finish() async {
        if let e = engine {
            e.stop()
            e.inputNode.removeTap(onBus: 0)
            engine = nil
        }
        inputCont.finish()
        try? await analyzer.finalizeAndFinishThroughEndOfInput()
        await resultsTask?.value
    }
}

func replay(path: String) async {
    guard let session = await Session.begin() else { exit(2) }

    do {
        let file = try AVAudioFile(forReading: URL(fileURLWithPath: path))
        guard let feed = session.feeder(from: file.processingFormat) else { exit(2) }
        let rate = file.processingFormat.sampleRate

        log("replaying \(path) (locale \(localeId), gate \(gateDb) dB)")

        while file.framePosition < file.length {
            let pos = Double(file.framePosition) / rate
            guard let buf = AVAudioPCMBuffer(pcmFormat: file.processingFormat, frameCapacity: 4096) else { break }
            try file.read(into: buf)
            if buf.frameLength == 0 { break }
            feed(buf, pos)
        }
    } catch {
        fail("engine_failed", "\(error)")
    }

    await session.finish()
    exit(0)
}

if let path = inputFile {
    await replay(path: path)
}

func readCommands() -> AsyncStream<String> {
    return AsyncStream { cont in
        Task.detached {
            do {
                for try await line in FileHandle.standardInput.bytes.lines {
                    cont.yield(line)
                }
            } catch {}
            cont.finish()
        }
    }
}

/// True when the microphone may be used, asking the user once if undecided.
func ensureMic() async -> Bool {
    if micState() == "undetermined" {
        _ = await AVCaptureDevice.requestAccess(for: .audio)
    }

    let state = micState()
    if state != "granted" {
        emit(["type": "permissions", "microphone": state])
        fail("mic_denied", "microphone access is \(state)")
        return false
    }
    return true
}

signal(SIGINT, SIG_IGN)
signal(SIGTERM, SIG_IGN)
var sigSources: [DispatchSourceSignal] = []
let (shutdownStream, shutdownCont) = AsyncStream<Void>.makeStream()
for s in [SIGINT, SIGTERM] {
    let src = DispatchSource.makeSignalSource(signal: s, queue: .main)
    src.setEventHandler { shutdownCont.yield() }
    src.resume()
    sigSources.append(src)
}

emit(["type": "ready", "locale": localeId, "version": protocolVersion])
log("ready (locale \(localeId), gate \(gateDb) dB)")

nonisolated(unsafe) var current: Session?

func stopCurrent() async {
    if let s = current {
        current = nil
        await s.finish()
    }
}

func handle(_ cmd: String) async -> Bool {
    switch cmd {
    case "start":
        if current != nil { return true }
        guard await ensureMic() else { return true }
        guard let s = await Session.begin() else { return true }
        if s.listen() {
            current = s
            emit(["type": "status", "state": "listening", "at_ms": Int(s.startedAtMs)])
        } else {
            await s.finish()
        }
    case "pause":
        await stopCurrent()
        emit(["type": "status", "state": "paused"])
    case "stop":
        await stopCurrent()
        emit(["type": "status", "state": "stopped"])
        return false
    case "permissions":
        emit(["type": "permissions", "microphone": micState()])
    default:
        fail("bad_command", "unknown command \(cmd)")
    }
    return true
}

let commands = readCommands()
let done = Task {
    for await line in commands {
        let text = line.trimmingCharacters(in: .whitespacesAndNewlines)
        if text.isEmpty { continue }

        guard let data = text.data(using: .utf8),
              let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let cmd = obj["cmd"] as? String
        else {
            fail("bad_command", "not a command: \(text)")
            continue
        }
        if await handle(cmd) == false { return }
    }
    // stdin closed: the parent is gone.
    await stopCurrent()
}

let signalled = Task {
    for await _ in shutdownStream {
        await stopCurrent()
        emit(["type": "status", "state": "stopped"])
        exit(0)
    }
}

await done.value
signalled.cancel()
exit(0)
