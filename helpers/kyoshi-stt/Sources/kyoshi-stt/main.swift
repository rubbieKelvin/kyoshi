// mic -> SpeechAnalyzer -> JSON lines on stdout (final results only).
// Usage: kyoshi-stt [--locale en-US] [--gate-db -45] [--hold-ms 400] [--wav out.wav] [--file in.wav] [--list-locales]
import AVFoundation
import Foundation
import Speech

func arg(_ name: String) -> String? {
    let a = CommandLine.arguments
    guard let i = a.firstIndex(of: name), i + 1 < a.count else { return nil }
    return a[i + 1]
}

func log(_ s: String) {
    FileHandle.standardError.write(Data((s + "\n").utf8))
}

func emit(_ obj: [String: Any]) {
    guard let d = try? JSONSerialization.data(withJSONObject: obj, options: [.sortedKeys]) else { return }
    FileHandle.standardOutput.write(d + Data("\n".utf8))
}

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

final class Gate: @unchecked Sendable {
    let threshold: Float
    let hold: Double
    var lastLoud: Double = -1e9

    init(threshold: Float, hold: Double) {
        self.threshold = threshold;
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

let locale = Locale(identifier: localeId)

guard await SpeechTranscriber.supportedLocales.contains(where: { $0.identifier(.bcp47) == locale.identifier(.bcp47) }) else {
    log("locale \(localeId) not supported; use --list-locales")
    exit(2)
}

let transcriber = SpeechTranscriber(
    locale: locale, transcriptionOptions: [], reportingOptions: [], attributeOptions: [.audioTimeRange])

if let req = try await AssetInventory.assetInstallationRequest(supporting: [transcriber]) {
    log("downloading speech assets for \(localeId)...")
    try await req.downloadAndInstall()
}

let analyzer = SpeechAnalyzer(modules: [transcriber])
guard let targetFormat = await SpeechAnalyzer.bestAvailableAudioFormat(compatibleWith: [transcriber]) else {
    log("no compatible audio format")
    exit(2)
}

let (inputStream, inputCont) = AsyncStream<AnalyzerInput>.makeStream()

let resultsTask = Task {
    do {
        for try await r in transcriber.results where r.isFinal {
            let text = String(r.text.characters).trimmingCharacters(in: .whitespacesAndNewlines)

            if text.isEmpty { continue }
            emit(["start": r.range.start.seconds, "end": r.range.end.seconds, "text": text])
        }
    } catch {
        log("results error: \(error)")
    }
}

try await analyzer.start(inputSequence: inputStream)

let gate = Gate(threshold: gateDb, hold: holdSec)

func makeFeeder(from inFormat: AVAudioFormat) -> (AVAudioPCMBuffer, Double) -> Void {
    guard let converter = AVAudioConverter(from: inFormat, to: targetFormat) else {
        log("cannot convert \(inFormat) -> \(targetFormat)")
        exit(2)
    }

    return { buf, now in
        gate.apply(buf, now: now)

        let ratio = targetFormat.sampleRate / inFormat.sampleRate
        let cap = AVAudioFrameCount(Double(buf.frameLength) * ratio) + 64

        guard let out = AVAudioPCMBuffer(pcmFormat: targetFormat, frameCapacity: cap) else { return }

        var supplied = false
        var err: NSError?

        converter.convert(to: out, error: &err) { _, status in
            if supplied { status.pointee = .noDataNow; return nil }
            supplied = true
            status.pointee = .haveData
            return buf
        }

        if err == nil, out.frameLength > 0 {
            inputCont.yield(AnalyzerInput(buffer: out))
        }
    }
}

if let path = inputFile {
    let file = try AVAudioFile(forReading: URL(fileURLWithPath: path))
    let feed = makeFeeder(from: file.processingFormat)
    let rate = file.processingFormat.sampleRate

    log("replaying \(path) (locale \(localeId), gate \(gateDb) dB)")

    while file.framePosition < file.length {
        let pos = Double(file.framePosition) / rate
        guard let buf = AVAudioPCMBuffer(pcmFormat: file.processingFormat, frameCapacity: 4096) else { break }
        try file.read(into: buf)
        if buf.frameLength == 0 { break }
        feed(buf, pos)
    }

    inputCont.finish()

    try await analyzer.finalizeAndFinishThroughEndOfInput()
    await resultsTask.value

    exit(0)
}

let engine = AVAudioEngine()
let inFormat = engine.inputNode.outputFormat(forBus: 0)
var wavFile: AVAudioFile?

if let p = wavPath {
    wavFile = try AVAudioFile(forWriting: URL(fileURLWithPath: p), settings: inFormat.settings)
}

let feed = makeFeeder(from: inFormat)
let t0 = Date()

engine.inputNode.installTap(onBus: 0, bufferSize: 4096, format: inFormat) { buf, _ in
    try? wavFile?.write(from: buf)
    feed(buf, Date().timeIntervalSince(t0))
}

engine.prepare()
try engine.start()
log("listening (locale \(localeId), gate \(gateDb) dB, analyzer format \(targetFormat.sampleRate) Hz). Ctrl-C to stop.")

signal(SIGINT, SIG_IGN)
let sig = DispatchSource.makeSignalSource(signal: SIGINT, queue: .main)

sig.setEventHandler {
    engine.stop()
    engine.inputNode.removeTap(onBus: 0)
    inputCont.finish()
    Task {
        try? await analyzer.finalizeAndFinishThroughEndOfInput()
        await resultsTask.value
        exit(0)
    }
}

sig.resume()
await withUnsafeContinuation { (_: UnsafeContinuation<Void, Never>) in }
