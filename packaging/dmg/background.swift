// Draws the window of the DMG: swift background.swift background.svg <folder> [pet.svg]
// In the folder it leaves 1.png and 2.png, for ordinary and Retina displays.
import AppKit

let words = CommandLine.arguments
let landscape = NSImage(contentsOfFile: words[1])!
let pet = words.count > 3 ? NSImage(contentsOfFile: words[3])! : nil
for scale in [1, 2] {
    let map = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 660 * scale, pixelsHigh: 420 * scale,
        bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
        colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    map.size = NSSize(width: 660, height: 420)
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: map)
    landscape.draw(in: NSRect(x: 0, y: 0, width: 660, height: 420))
    // Clawd Alive's canvas is 45 units, with the feet at 22.5 across and 40 down: 6 points each,
    // standing in the middle, on the hill.
    pet?.draw(in: NSRect(x: 195, y: 130, width: 270, height: 270))
    let title = NSAttributedString(string: "Clawd Native", attributes: [
        .font: NSFont(descriptor: NSFont.systemFont(ofSize: 38, weight: .heavy).fontDescriptor.withDesign(.rounded)!, size: 38)!,
        .foregroundColor: NSColor(deviceRed: 0.239, green: 0.11, blue: 0.094, alpha: 1)])
    title.draw(at: NSPoint(x: (660 - title.size().width) / 2, y: 336))
    NSGraphicsContext.current!.flushGraphics()
    try! map.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: "\(words[2])/\(scale).png"))
}
