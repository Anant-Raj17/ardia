import ArdiaCoreKit
import Foundation

nonisolated struct SavedDownloads {
  private let names: Set<String>
  private let namesByCleanName: [String: [String]]
  private let recordsByName: [String: [DownloadRecord]]
  private let directory: URL?

  init(directory: URL?, listed records: [DownloadRecord]) {
    let found = directory.flatMap { try? FileManager.default.contentsOfDirectory(atPath: $0.path(percentEncoded: false)) } ?? []
    self.directory = directory
    names = Set(found)
    namesByCleanName = Dictionary(grouping: found) { cleanFileName(name: $0) }
    recordsByName = Dictionary(grouping: records.filter { $0.state == .finished }, by: \.fileName)
  }

  func file(of record: DownloadRecord) -> URL? {
    let named = names.contains(record.fileName) ? [record.fileName] : []
    let alike = (namesByCleanName[record.fileName] ?? []).filter { !named.contains($0) }
    guard !(named.isEmpty && alike.isEmpty) else { return nil }
    let found = savedFile(
      record: record, listed: recordsByName[record.fileName] ?? [], namedMadeMs: named.map(madeMs), alikeMadeMs: alike.map(madeMs))
    return switch found {
    case .named(let index): directory?.appending(path: named[Int(index)])
    case .alike(let index): directory?.appending(path: alike[Int(index)])
    case .gone: nil
    }
  }

  private func madeMs(_ name: String) -> Int64 {
    let file = directory?.appending(path: name)
    return (try? file?.resourceValues(forKeys: [.creationDateKey]).creationDate?.unixMilliseconds) ?? .min
  }
}
