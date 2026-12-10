@preconcurrency import AVFoundation
import Foundation
import Speech

// threadline-voice [--lang ko-KR] [--file audio] [--check]
// Reads "stop" or "cancel" lines on stdin; writes one JSON object per line on stdout.

let out = FileHandle.standardOutput
let lock = NSLock()

func emit(_ fields: [String: Any]) {
    guard let data = try? JSONSerialization.data(withJSONObject: fields), let line = String(data: data, encoding: .utf8) else { return }
    lock.lock()
    out.write((line + "\n").data(using: .utf8)!)
    lock.unlock()
}

func fail(_ code: String, _ message: String) -> Never {
    emit(["event": "error", "code": code, "message": message])
    exit(1)
}

func finish(_ text: String) -> Never {
    emit(["event": "final", "text": text.trimmingCharacters(in: .whitespacesAndNewlines)])
    exit(0)
}

@_silgen_name("responsibility_spawnattrs_setdisclaim")
func responsibility_spawnattrs_setdisclaim(_ attrs: UnsafeMutablePointer<posix_spawnattr_t?>, _ disclaim: Int32) -> Int32

// macOS asks the responsible app for permission. Started from a terminal or a dev build that is the
// terminal, whose Info.plist has no microphone or speech text, so the system would kill us. Disclaiming
// makes this helper, with its own embedded Info.plist, the one that asks.
func relaunchDisclaimed() -> Never {
    var attrs: posix_spawnattr_t?
    posix_spawnattr_init(&attrs)
    _ = responsibility_spawnattrs_setdisclaim(&attrs, 1)
    var env = ProcessInfo.processInfo.environment
    env["THREADLINE_VOICE_CHILD"] = "1"
    let argv: [UnsafeMutablePointer<CChar>?] = CommandLine.arguments.map { strdup($0) } + [nil]
    let envp: [UnsafeMutablePointer<CChar>?] = env.map { strdup("\($0.key)=\($0.value)") } + [nil]
    var pid: pid_t = 0
    let rc = posix_spawn(&pid, CommandLine.arguments[0], nil, &attrs, argv, envp)
    if rc != 0 { fail("failed", "Could not start: \(rc)") }
    var status: Int32 = 0
    waitpid(pid, &status, 0)
    exit((status >> 8) & 0xff)
}

func option(_ name: String) -> String? {
    let args = CommandLine.arguments
    guard let i = args.firstIndex(of: name), i + 1 < args.count else { return nil }
    return args[i + 1]
}

func micStatus() -> String {
    switch AVCaptureDevice.authorizationStatus(for: .audio) {
    case .authorized: return "authorized"
    case .denied: return "denied"
    case .restricted: return "restricted"
    default: return "not_determined"
    }
}

func authorizeMic() {
    let done = DispatchSemaphore(value: 0)
    var granted = AVCaptureDevice.authorizationStatus(for: .audio) == .authorized
    if AVCaptureDevice.authorizationStatus(for: .audio) == .notDetermined {
        AVCaptureDevice.requestAccess(for: .audio) { ok in
            granted = ok
            done.signal()
        }
        done.wait()
    }
    if !granted { fail("mic_denied", "The microphone isn't allowed.") }
}

func level(_ buffer: AVAudioPCMBuffer) -> Double {
    guard let samples = buffer.floatChannelData?[0] else { return 0 }
    let n = Int(buffer.frameLength)
    var sum: Float = 0
    for i in 0..<n { sum += samples[i] * samples[i] }
    return n > 0 ? min(1, Double(sqrt(sum / Float(n))) * 8) : 0
}

/// Starts the microphone and hands every buffer to `onBuffer`.
func startMic(_ onBuffer: @escaping (AVAudioPCMBuffer) -> Void) -> AVAudioEngine {
    let engine = AVAudioEngine()
    let input = engine.inputNode
    let format = input.outputFormat(forBus: 0)
    if format.sampleRate == 0 || format.channelCount == 0 { fail("no_mic", "No microphone found.") }
    var last = Date.distantPast
    input.installTap(onBus: 0, bufferSize: 2048, format: format) { buffer, _ in
        onBuffer(buffer)
        if Date().timeIntervalSince(last) > 0.1 {
            last = Date()
            emit(["event": "level", "value": level(buffer)])
        }
    }
    engine.prepare()
    do { try engine.start() } catch { fail("no_mic", error.localizedDescription) }
    return engine
}

/// Lines from stdin: `onStop` for "stop"; "cancel" and the end of input quit at once.
func listenForCommands(onStop: @escaping () -> Void) {
    Thread.detachNewThread {
        while let line = readLine() {
            switch line.trimmingCharacters(in: .whitespaces) {
            case "stop": onStop()
            case "cancel":
                emit(["event": "cancelled"])
                exit(0)
            default: break
            }
        }
        exit(0)
    }
}

// MARK: macOS 26 and later: SpeechAnalyzer, fully on device, no speech permission needed.

#if compiler(>=6.2)
@available(macOS 26.0, *)
final class Analyzer {
    let transcriber: SpeechTranscriber
    let analyzer: SpeechAnalyzer
    var done = ""
    var volatile = ""

    init(lang: String, live: Bool) async {
        let locale = Locale(identifier: lang)
        let supported = await SpeechTranscriber.supportedLocales
        guard let match = supported.first(where: { $0.identifier(.bcp47) == locale.identifier(.bcp47) }) else {
            fail("unsupported", "\(lang) can't be recognized on this Mac.")
        }
        transcriber = SpeechTranscriber(locale: match, transcriptionOptions: [], reportingOptions: live ? [.volatileResults] : [], attributeOptions: [])
        do {
            if let install = try await AssetInventory.assetInstallationRequest(supporting: [transcriber]) {
                emit(["event": "preparing"])
                try await install.downloadAndInstall()
            }
        } catch {
            fail("model", error.localizedDescription)
        }
        analyzer = SpeechAnalyzer(modules: [transcriber])
    }

    var text: String { (done + volatile).trimmingCharacters(in: .whitespaces) }

    func collect() -> Task<Void, Never> {
        Task {
            do {
                for try await result in transcriber.results {
                    let piece = String(result.text.characters)
                    if result.isFinal {
                        done += piece
                        volatile = ""
                    } else {
                        volatile = piece
                    }
                    emit(["event": "partial", "text": text])
                }
            } catch {
                fail("failed", error.localizedDescription)
            }
        }
    }

    func file(_ path: String) async {
        let reading = collect()
        do {
            let audio = try AVAudioFile(forReading: URL(fileURLWithPath: path))
            if let last = try await analyzer.analyzeSequence(from: audio) {
                try await analyzer.finalizeAndFinish(through: last)
            } else {
                await analyzer.cancelAndFinishNow()
            }
        } catch {
            fail("failed", error.localizedDescription)
        }
        await reading.value
        finish(text)
    }

    func live() async {
        guard let format = await SpeechAnalyzer.bestAvailableAudioFormat(compatibleWith: [transcriber]) else { fail("failed", "No audio format.") }
        let (stream, feed) = AsyncStream<AnalyzerInput>.makeStream()
        var converter: AVAudioConverter?
        let engine = startMic { buffer in
            if converter == nil { converter = AVAudioConverter(from: buffer.format, to: format) }
            guard let converter = converter else { return }
            let capacity = AVAudioFrameCount(Double(buffer.frameLength) * format.sampleRate / buffer.format.sampleRate) + 16
            guard let converted = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: capacity) else { return }
            var given = false
            converter.convert(to: converted, error: nil) { _, status in
                if given {
                    status.pointee = .noDataNow
                    return nil
                }
                given = true
                status.pointee = .haveData
                return buffer
            }
            feed.yield(AnalyzerInput(buffer: converted))
        }
        let reading = collect()
        do { try await analyzer.start(inputSequence: stream) } catch { fail("failed", error.localizedDescription) }
        emit(["event": "ready"])
        listenForCommands {
            engine.stop()
            engine.inputNode.removeTap(onBus: 0)
            feed.finish()
            Task {
                try? await self.analyzer.finalizeAndFinishThroughEndOfInput()
                await reading.value
                finish(self.text)
            }
            DispatchQueue.global().asyncAfter(deadline: .now() + 5) { finish(self.text) }
        }
    }
}
#endif

// MARK: macOS 12 to 15: SFSpeechRecognizer with on-device recognition only.

func authorizeSpeech() {
    let done = DispatchSemaphore(value: 0)
    var status = SFSpeechRecognizer.authorizationStatus()
    if status == .notDetermined {
        SFSpeechRecognizer.requestAuthorization { s in
            status = s
            done.signal()
        }
        done.wait()
    }
    if status != .authorized { fail("speech_denied", "Speech recognition isn't allowed.") }
}

var lastText = ""
var task: SFSpeechRecognitionTask?

func legacy(lang: String, file: String?) {
    authorizeSpeech()
    guard let recognizer = SFSpeechRecognizer(locale: Locale(identifier: lang)) else { fail("unsupported", "\(lang) can't be recognized on this Mac.") }
    if !recognizer.supportsOnDeviceRecognition { fail("unsupported", "\(lang) can't be recognized on this Mac.") }
    if !recognizer.isAvailable { fail("unavailable", "Speech recognition isn't available right now.") }
    let handle: (SFSpeechRecognitionResult?, Error?) -> Void = { result, error in
        if let result = result {
            lastText = result.bestTranscription.formattedString
            if result.isFinal { finish(lastText) }
            emit(["event": "partial", "text": lastText])
        } else if let error = error as NSError? {
            // 1110: nothing was said. 216, 301: the request ended early.
            if [1110, 216, 301].contains(error.code) { finish(lastText) }
            fail("failed", error.localizedDescription)
        }
    }
    if let file = file {
        let request = SFSpeechURLRecognitionRequest(url: URL(fileURLWithPath: file))
        request.requiresOnDeviceRecognition = true
        task = recognizer.recognitionTask(with: request, resultHandler: handle)
        return
    }
    authorizeMic()
    let request = SFSpeechAudioBufferRecognitionRequest()
    request.requiresOnDeviceRecognition = true
    request.shouldReportPartialResults = true
    let engine = startMic { request.append($0) }
    task = recognizer.recognitionTask(with: request, resultHandler: handle)
    emit(["event": "ready"])
    listenForCommands {
        engine.stop()
        engine.inputNode.removeTap(onBus: 0)
        request.endAudio()
        DispatchQueue.global().asyncAfter(deadline: .now() + 5) { finish(lastText) }
    }
}

if CommandLine.arguments.contains("--check") {
    emit(["event": "status", "mic": micStatus()])
    exit(0)
}
let lang = option("--lang") ?? "en-US"
let file = option("--file")
var asksPermission = file == nil
if #unavailable(macOS 26.0) { asksPermission = true }
// Inside Threadline.app the app itself asks, with its own Info.plist.
let inApp = CommandLine.arguments[0].contains(".app/Contents/")
if asksPermission && !inApp && ProcessInfo.processInfo.environment["THREADLINE_VOICE_CHILD"] == nil {
    relaunchDisclaimed()
}
var started = false
#if compiler(>=6.2)
if #available(macOS 26.0, *) {
    started = true
    Task {
        if file == nil { authorizeMic() }
        let a = await Analyzer(lang: lang, live: file == nil)
        if let file = file { await a.file(file) } else { await a.live() }
    }
}
#endif
if !started { legacy(lang: lang, file: file) }
RunLoop.main.run()
