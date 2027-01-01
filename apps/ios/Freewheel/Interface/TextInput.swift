import SwiftUI

/// One field, its name above.
struct TextInput: View {
    let label: LocalizedStringResource
    var example = ""
    @Binding var text: String

    @FocusState private var isFocused: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: Space.sm) {
            Text(label).font(.subheadline.weight(.semibold)).accessibilityHidden(true)
            TextField(text: $text, prompt: Text(verbatim: example), axis: .horizontal) { Text(label) }
                .font(.body)
                .focused($isFocused)
                .padding(.horizontal, Space.lg)
                .frame(minHeight: Height.action)
                .background(Palette.card, in: .rect(cornerRadius: Radius.tile))
                .overlay {
                    RoundedRectangle(cornerRadius: Radius.tile)
                        .strokeBorder(isFocused ? Palette.foreground : Palette.edge, lineWidth: 2)
                }
        }
    }
}
