import ControlRoom
import SwiftUI

/// Step 1: where the server is.
struct AddressScreen: View {
    let goOn: (ServerAddress) -> Void

    @State private var typed = ""
    @FocusState private var isTyping: Bool

    var body: some View {
        ScreenLayout {
            StepProgress(step: 1, total: 2)
            Headline(title: Text(.addressTitle), why: Text(.addressWhy))
            TextInput(label: .serverAddress, example: "10.9.0.1", text: $typed)
                .keyboardType(.URL)
                .textContentType(.URL)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .submitLabel(.continue)
                .focused($isTyping)
                .onSubmit(check)
        } actions: {
            ActionButton(label: .carryOn, act: check).disabled(address == nil)
        }
        .navigationBarTitleDisplayMode(.inline)
        // Coming back to correct it, the address is shown whole first: asked for during that movement, the keyboard would
        // cover the field and the button.
        .onAppear { isTyping = typed.isEmpty }
    }

    private func check() {
        guard let address else { return }
        goOn(address)
    }

    private var address: ServerAddress? { ServerAddress(typed: typed) }
}
