import ControlRoom
import Testing

@Suite("The server's address, as people type it")
struct ServerAddressTests {
    @Test(arguments: [
        ("10.9.0.1", "http://10.9.0.1:7000"),
        (" 10.9.0.1:7100 ", "http://10.9.0.1:7100"),
        ("http://10.9.0.1:7000/", "http://10.9.0.1:7000"),
        ("https://live.example.org/room?x=1", "https://live.example.org"),
        ("[fd00::1]:7000", "http://[fd00::1]:7000"),
    ])
    func understood(typed: String, url: String) {
        #expect(ServerAddress(typed: typed)?.url.absoluteString == url)
    }

    @Test(arguments: ["", "   ", "my server", "ftp://10.9.0.1", "http://", "http://me:secret@10.9.0.1"])
    func refused(typed: String) {
        #expect(ServerAddress(typed: typed) == nil)
    }

    @Test func shownWithoutItsScheme() {
        #expect(ServerAddress(typed: "10.9.0.1")?.shown == "10.9.0.1:7000")
    }
}
