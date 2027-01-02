import SwiftUI

/// A screen with nothing yet: what will be there.
struct EmptyNote: View {
    let symbol: String
    let title: Text
    let why: Text

    var body: some View {
        VStack(spacing: Space.md) {
            Image(systemName: symbol)
                .font(.largeTitle)
                .foregroundStyle(Palette.mutedForeground)
                .accessibilityHidden(true)
            title.font(.title3.bold())
            why.font(.body).foregroundStyle(Palette.mutedForeground)
        }
        .multilineTextAlignment(.center)
        .frame(maxWidth: .infinity)
        .padding(.vertical, 64)
        .accessibilityElement(children: .combine)
    }
}
