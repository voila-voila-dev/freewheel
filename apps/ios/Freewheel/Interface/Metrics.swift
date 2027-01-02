import CoreGraphics

/// On a 4-point grid.
enum Space {
    static let xs: CGFloat = 4
    static let sm: CGFloat = 8
    static let md: CGFloat = 12
    static let lg: CGFloat = 16
    static let xl: CGFloat = 24
}

enum Radius {
    static let tile: CGFloat = 12
    static let surface: CGFloat = 16
}

enum Height {
    static let row: CGFloat = 56
    /// The one main button, pressed with a glove on.
    static let action: CGFloat = 56
    static let tile: CGFloat = 36
}
