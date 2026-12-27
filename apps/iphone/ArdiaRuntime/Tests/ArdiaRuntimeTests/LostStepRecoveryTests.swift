import Foundation
import Testing
import WebKit
@testable import ArdiaRuntime
@testable import ArdiaWeb

@Suite("Back and Forward show the page after WebKit lost the copy it kept", .serialized, .clearsWebsiteData, .timeLimit(.minutes(5)))
struct LostStepRecoveryTests {
  enum Loss: CaseIterable, Sendable {
    case cleared, lowMemory

    func happen() {
      switch self {
      case .cleared:
        Task { await WKWebsiteDataStore.default().removeData(ofTypes: WKWebsiteDataStore.allWebsiteDataTypes(), modifiedSince: .distantPast) }
      case .lowMemory:
        CFNotificationCenterPostNotification(
          CFNotificationCenterGetDarwinNotifyCenter(), CFNotificationName("org.WebKit.lowMemory" as CFString), nil, nil, true)
      }
    }
  }

  private static func visit(_ url: URL, in tab: WebTab, _ view: WKWebView, by move: () -> Void) async throws {
    move()
    try await waitForPage(url.absoluteString, seen: { ", WebKit is at \(view.url?.absoluteString ?? "nothing"), loading \(view.isLoading)" }) {
      guard !view.isLoading, view.url == url, tab.lastCommittedURL == url else { return false }
      return await PageTitleCommitTests.answers(view, "location.href == '\(url.absoluteString)' && document.readyState == 'complete'")
    }
  }

  @Test("The page appears by itself and the tab keeps its history", arguments: Loss.allCases, ["127.0.0.1", "localhost"])
  func stepsRecover(loss: Loss, host: String) async throws {
    let server = try await SiteServer()
    defer { server.stop() }
    try await PageTitleCommitTests.browse(title: "") { _, tab, view, _ in
      let first = try server.address("/untitled"), second = try server.address("/titled", host: host)
      try await Self.visit(first, in: tab, view) { tab.load(first) }
      try await Self.visit(second, in: tab, view) { tab.load(second) }
      var losesNext = false
      try #require(tab.session).prepareNavigation = { _, _, _ in
        guard losesNext else { return }
        losesNext = false
        loss.happen()
      }
      for _ in 1...3 {
        losesNext = true
        try await Self.visit(first, in: tab, view) { tab.goBack() }
        #expect(StepWhileWaitingTests.history(view) == [[], [first], [second]])
        losesNext = true
        try await Self.visit(second, in: tab, view) { tab.goForward() }
        #expect(StepWhileWaitingTests.history(view) == [[first], [second], []])
      }
      #expect(tab.lostStep.secondTries <= 6, "each step is tried again at most once")
      if loss == .cleared, host == "127.0.0.1" { #expect(tab.lostStep.secondTries > 0, "nothing was lost, so this tested nothing") }
    }
  }

  @Test("A slow page is asked for once, and Stop ends the wait")
  func slowPageIsLeftAlone() async throws {
    let server = try await SiteServer()
    defer { server.stop() }
    try await PageTitleCommitTests.browse(title: "") { _, tab, view, _ in
      let first = try server.address("/untitled"), second = try server.address("/titled")
      try await Self.visit(first, in: tab, view) { tab.load(first) }
      try await Self.visit(second, in: tab, view) { tab.load(second) }
      await WKWebsiteDataStore.default().removeData(ofTypes: WKWebsiteDataStore.allWebsiteDataTypes(), modifiedSince: .distantPast)
      tab.lostStep.patienceToShow = .milliseconds(20)
      server.silentPath = "/untitled"
      let asked = server.connections.count
      tab.goBack()
      try await waitForPage("the server to be asked") { server.isAsked }
      try await Task.sleep(for: .milliseconds(500))
      #expect(server.connections.count == asked + 1)
      #expect(tab.lostStep.secondTries == 0)
      tab.stopLoading()
      try await waitForPage("Stop to end the load") { !view.isLoading }
      #expect(tab.lostStep.secondTries == 0)
    }
  }
}
