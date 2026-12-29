import Foundation
import Vision
import PDFKit
import AppKit

struct OcrOutput: Codable {
    let engine: String
    let confidence: Double
    let text: String
}

func recognizeCGImage(_ cgImage: CGImage) -> (String, Double) {
    var recognizedLines: [String] = []
    var totalConfidence: Float = 0
    var count: Int = 0

    let request = VNRecognizeTextRequest { req, _ in
        guard let observations = req.results as? [VNRecognizedTextObservation] else { return }
        // Sort top-to-bottom cleanly using Vision normalized boundingBox (origin bottom-left),
        // then cluster same-row observations left-to-right into single lines so tables stay intact.
        let sorted = observations.sorted { a, b in
            let ay = a.boundingBox.midY
            let by = b.boundingBox.midY
            if abs(ay - by) > 0.015 {
                return ay > by
            }
            return a.boundingBox.minX < b.boundingBox.minX
        }
        var currentRow: [String] = []
        var currentRowMidY: CGFloat? = nil
        for obs in sorted {
            if let top = obs.topCandidates(1).first {
                let midY = obs.boundingBox.midY
                if let rowY = currentRowMidY, abs(rowY - midY) > 0.015 {
                    if !currentRow.isEmpty {
                        recognizedLines.append(currentRow.joined(separator: " "))
                        currentRow.removeAll()
                    }
                    currentRowMidY = midY
                } else if currentRowMidY == nil {
                    currentRowMidY = midY
                }
                currentRow.append(top.string)
                totalConfidence += top.confidence
                count += 1
            }
        }
        if !currentRow.isEmpty {
            recognizedLines.append(currentRow.joined(separator: " "))
        }
    }
    request.recognitionLevel = .accurate
    request.usesLanguageCorrection = true

    let handler = VNImageRequestHandler(cgImage: cgImage, options: [:])
    try? handler.perform([request])

    let avgConf = count > 0 ? Double(totalConfidence) / Double(count) : 0.0
    return (recognizedLines.joined(separator: "\n"), avgConf)
}

guard CommandLine.arguments.count >= 2 else {
    fputs("Usage: apple_ocr <file_path>\n", stderr)
    exit(1)
}

let path = CommandLine.arguments[1]
let url = URL(fileURLWithPath: path)
let ext = url.pathExtension.lowercased()

var allText: [String] = []
var confSum = 0.0
var pageCount = 0

if ext == "pdf" {
    if let doc = PDFDocument(url: url) {
        let n = min(doc.pageCount, 20)
        for idx in 0..<n {
            if let page = doc.page(at: idx) {
                let bounds = page.bounds(for: .mediaBox)
                let scale: CGFloat = 2.0
                let width = max(Int(bounds.width * scale), 100)
                let height = max(Int(bounds.height * scale), 100)
                let img = page.thumbnail(of: NSSize(width: width, height: height), for: .mediaBox)
                var rect = NSRect(origin: .zero, size: img.size)
                if let cg = img.cgImage(forProposedRect: &rect, context: nil, hints: nil) {
                    let (t, c) = recognizeCGImage(cg)
                    if !t.isEmpty {
                        allText.append(t)
                        confSum += c
                        pageCount += 1
                    }
                }
            }
        }
    }
} else {
    if let nsImg = NSImage(contentsOf: url) {
        var rect = NSRect(origin: .zero, size: nsImg.size)
        if let cg = nsImg.cgImage(forProposedRect: &rect, context: nil, hints: nil) {
            let (t, c) = recognizeCGImage(cg)
            allText.append(t)
            confSum += c
            pageCount = 1
        }
    }
}

let result = OcrOutput(
    engine: "apple_vision_vnrecognizetext_v1",
    confidence: pageCount > 0 ? confSum / Double(pageCount) : 0.0,
    text: allText.joined(separator: "\n\n")
)

let encoder = JSONEncoder()
if let data = try? encoder.encode(result), let str = String(data: data, encoding: .utf8) {
    print(str)
}
