import ControlRoom
import SwiftUI

/// Step 2: whether it answers, and what to do when it does not.
struct CheckScreen: View {
    let address: ServerAddress
    let goOn: () -> Void

    @State private var problem: LinkProblem?
    @State private var tries = 0

    var body: some View {
        ScreenLayout {
            StepProgress(step: 2, total: 2)
            if let problem {
                Headline(title: Text(problem.title), why: Text(problem.advice))
                RowGroup {
                    RowLabel(symbol: "server.rack", title: Text(.server), value: Text(address.shown), end: .none)
                }
            } else {
                Headline(title: Text(.checking), why: Text(.checkingWhy(address: address.shown)))
                ProgressView().controlSize(.large).frame(maxWidth: .infinity).padding(.top, Space.xl)
            }
        } actions: {
            if problem != nil {
                ActionButton(label: .tryAgain) { tries += 1 }
            }
        }
        .navigationBarTitleDisplayMode(.inline)
        .task(id: tries) {
            problem = nil
            do throws(LinkProblem) {
                try await ServerCheck.run(HTTPRoomLink(address))
                goOn()
            } catch {
                if !Task.isCancelled { problem = error }
            }
        }
    }
}

extension LinkProblem {
    fileprivate var title: LocalizedStringResource {
        switch self {
        case .unreachable: .unreachableTitle
        case .notWelcome: .notWelcomeTitle
        case .notAServer: .notAServerTitle
        }
    }

    fileprivate var advice: LocalizedStringResource {
        switch self {
        case .unreachable: .unreachableAdvice
        case .notWelcome: .notWelcomeAdvice
        case .notAServer: .notAServerAdvice
        }
    }
}

struct ConnectedScreen: View {
    let goOn: () -> Void

    var body: some View {
        DoneLayout(title: Text(.connectedTitle), next: Text(.connectedNext), label: .openControlRoom, goOn: goOn)
    }
}
