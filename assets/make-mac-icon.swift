// icon-source.png から macOS のアプリアイコン用の icon-mac.png (1024 px) を作る
//   swift assets/make-mac-icon.swift
// macOS のアイコンの決まりに合わせ、1024 の中に 824 の角丸を置き、外側は透明にする。
import AppKit

let dir = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
guard let source = NSImage(contentsOf: dir.appendingPathComponent("icon-source.png")),
      let cg = source.cgImage(forProposedRect: nil, context: nil, hints: nil) else {
    fatalError("icon-source.png を読めません")
}

let size = 1024, body = 824.0, margin = 100.0
let space = CGColorSpace(name: CGColorSpace.sRGB)!
let ctx = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0,
                    space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
ctx.interpolationQuality = .high

let rect = CGRect(x: margin, y: margin, width: body, height: body)
ctx.addPath(CGPath(roundedRect: rect, cornerWidth: body * 0.225, cornerHeight: body * 0.225, transform: nil))
ctx.clip()
// make-icons.ps1 と同じく、元絵の黄色の角丸 (101, 101, 822, 822) を切り出す
let scale = body / 822.0
let origin = margin - 101.0 * scale
ctx.setFillColor(CGColor(red: 1, green: 1, blue: 1, alpha: 1))
ctx.fill(rect)
ctx.draw(cg, in: CGRect(x: origin, y: origin, width: Double(cg.width) * scale, height: Double(cg.height) * scale))

let out = NSBitmapImageRep(cgImage: ctx.makeImage()!)
try! out.representation(using: .png, properties: [:])!.write(to: dir.appendingPathComponent("icon-mac.png"))
print("done")
