import SwiftUI

/// One field, its name above.
struct TextInput: View {
    let label: LocalizedStringResource
    var example = ""
    @Binding var text: String

    @FocusState private var isFocused: Bool
    @Environment(\.scroller) private var scroller
    @Namespace private var field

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
        .id(field)
        // With large text on a small phone, the keyboard would hide what is being written.
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardDidShowNotification)) { _ in
            if isFocused { withAnimation { scroller?.scrollTo(field, anchor: .bottom) } }
        }
    }
}
