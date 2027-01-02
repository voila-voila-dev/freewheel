import SwiftUI

/// Black and white, as `@voila.dev/ui-mobile`'s theme: a hue only where it means something.
enum Palette {
    static let background = Color(light: 0xFFFFFF, dark: 0x060606)
    static let foreground = Color(light: 0x0A0A0A, dark: 0xF5F5F5)
    static let card = Color(light: 0xFFFFFF, dark: 0x0C0C0C)
    /// Quiet fills: tiles, tracks, places without a picture.
    static let muted = Color(light: 0xF4F4F4, dark: 0x161616)
    static let mutedForeground = Color(light: 0x5D5D5D, dark: 0x929292)
    static let border = Color(light: 0xEBEBEB, dark: 0x1D1D1D)
    /// The edge of a field or of an outlined button, which the eye must find.
    static let edge = Color(light: 0x808080, dark: 0x636363)
}

/// What a colour says.
enum Tone {
    case neutral, success, warning, danger

    var solid: Color {
        switch self {
        case .neutral: Palette.foreground
        case .success: Color(light: 0x15803D, dark: 0x00BC7D)
        case .warning: Color(light: 0xF59F0A, dark: 0xFFB900)
        case .danger: Color(light: 0xDC2626, dark: 0xFF6467)
        }
    }

    var onSolid: Color {
        switch self {
        case .neutral, .success, .danger: Palette.background
        case .warning: Color(light: 0x0A0A0A, dark: 0x060606)
        }
    }

    var soft: Color {
        switch self {
        case .neutral: Palette.muted
        case .success: Color(light: 0xE3F0E8, dark: 0x052A1E)
        case .warning: Color(light: 0xFEF4E2, dark: 0x382A05)
        case .danger: Color(light: 0xFBE5E5, dark: 0x381919)
        }
    }

    /// Text and icons on `soft` or on the screen: read at 4.5:1 on both.
    var ink: Color {
        switch self {
        case .neutral: Palette.foreground
        case .success: Color(light: 0x137238, dark: 0x00BC7D)
        case .warning: Color(light: 0x8A5300, dark: 0xFFB900)
        case .danger: Color(light: 0xC42020, dark: 0xFF7C7E)
        }
    }
}

extension Color {
    fileprivate init(light: UInt32, dark: UInt32) {
        self.init(uiColor: UIColor { $0.userInterfaceStyle == .dark ? UIColor(hex: dark) : UIColor(hex: light) })
    }
}

extension UIColor {
    fileprivate convenience init(hex: UInt32) {
        let channel = { (shift: UInt32) in CGFloat((hex >> shift) & 0xFF) / 255 }
        self.init(red: channel(16), green: channel(8), blue: channel(0), alpha: 1)
    }
}
