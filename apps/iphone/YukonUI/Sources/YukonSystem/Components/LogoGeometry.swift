import SwiftUI

nonisolated enum LogoGeometry {
  struct Shape {
    var path: Path
    var top: Color
    var bottom: Color
  }

  static let canvas = CGRect(x: 102, y: 102, width: 820, height: 820)
  static var aspectRatio: CGFloat { canvas.width / canvas.height }

  static func shapes(in rect: CGRect) -> [Shape] {
    let scale = min(rect.width / canvas.width, rect.height / canvas.height)
    let transform = CGAffineTransform(translationX: rect.minX, y: rect.minY)
      .scaledBy(x: scale, y: scale)
      .translatedBy(x: -canvas.minX, y: -canvas.minY)
    return [
      Shape(path: sun.applying(transform), top: Color(systemHex: 0xC4E7FF), bottom: Color(systemHex: 0x517BDC)),
      Shape(path: backHill.applying(transform), top: Color(systemHex: 0x00C5FF), bottom: Color(systemHex: 0x0658EB)),
      Shape(path: frontHill.applying(transform), top: Color(systemHex: 0x142ED1), bottom: Color(systemHex: 0x080555)),
    ]
  }

  static let sun = path(svg: "M320.7 425.4 C337.4 441.3 356.1 442.7 377.6 428.8 C442 388.6 555.7 268.1 618 191.8 C633.3 173.8 647.8 170.4 663.1 189.1 C710.2 245.9 803.1 348.5 856.4 409.4 L834.9 444.1 L692.9 409.4 L477.4 525.9 Z")

  static let backHill = path(svg: "M108 545.3 C130.9 506.5 208.5 433 250.7 405.3 C266 395.6 278.5 397.7 295.1 406.7 L337.4 432.3 C365.1 450.3 378.3 451 438.5 424 C523.8 385.2 638.1 328.4 687.3 311 C699.8 306.2 703.3 308.3 714.4 314.5 C772.6 349.8 833.6 390.7 856.4 409.4 L893.8 472.5 C880 462.1 850.9 467 815.5 476 C700.5 506.5 573.7 542.5 506.5 563.3 C491.2 568.1 481.5 565.4 464.2 559.1 C392.1 531.4 286.8 494 234.1 476.7 C229.9 519.6 360.2 556.4 407.4 613.9 L257 583.4 L144 551.5 Z")

  static let frontHill = path(svg: "M108 545.3 C133.6 512.7 171.7 526.6 229.3 548.7 C278.5 566.7 354.7 590.3 407.4 613.9 C440.6 644.4 355.4 665.2 272.2 730.3 C220.2 692.9 160 656.1 121.8 613.2 C104.5 593.1 96.2 570.9 108 545.3 Z M496.1 846 C455.2 833.6 504.4 661.7 558.4 613.2 C597.9 575.1 794.7 496.8 854.3 486.4 C882.8 481.5 902.2 484.3 909.8 503.7 C943 584.8 904.9 609.7 874.4 631.9 C789.2 696.3 557.7 855.7 496.1 846 Z")

  static func path(svg: String) -> Path {
    var path = Path()
    var numbers: [CGFloat] = []
    var command: Character = "M"
    func flush() {
      switch command {
      case "M" where numbers.count == 2:
        path.move(to: CGPoint(x: numbers[0], y: numbers[1]))
      case "L" where numbers.count == 2:
        path.addLine(to: CGPoint(x: numbers[0], y: numbers[1]))
      case "C" where numbers.count == 6:
        path.addCurve(
          to: CGPoint(x: numbers[4], y: numbers[5]),
          control1: CGPoint(x: numbers[0], y: numbers[1]),
          control2: CGPoint(x: numbers[2], y: numbers[3])
        )
      default:
        break
      }
      numbers.removeAll()
    }
    let arity: [Character: Int] = ["M": 2, "L": 2, "C": 6]
    var token = ""
    func endNumber() {
      guard let value = Double(token) else { return }
      token = ""
      numbers.append(CGFloat(value))
      if numbers.count == arity[command] { flush() }
    }
    for character in svg {
      if character.isLetter {
        endNumber()
        command = character
        if character == "Z" { path.closeSubpath() }
      } else if character == " " {
        endNumber()
      } else {
        token.append(character)
      }
    }
    endNumber()
    return path
  }
}
