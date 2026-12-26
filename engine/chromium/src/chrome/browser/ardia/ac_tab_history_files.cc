// Copyright 2026 Ardia. Apache-2.0.

#include "chrome/browser/ardia/ac_tab_history_files.h"

#include <optional>
#include <string>
#include <utility>

#include "base/files/file.h"
#include "base/files/file_enumerator.h"
#include "base/files/file_util.h"
#include "base/json/json_reader.h"
#include "base/no_destructor.h"
#include "base/strings/string_util.h"
#include "base/values.h"

namespace ardia {

namespace {

constexpr char kTabHistoryDir[] = "Ardia Tab History";
constexpr char kTabHistoryCleared[] = "Ardia Tab History Cleared";
constexpr char kTabHistoryUncleared[] = "Ardia Tab History Uncleared";

std::string ReadTabHistoryGeneration(const base::FilePath& path) {
  std::string generation;
  base::ReadFileToStringWithMaxSize(path, &generation, 64);
  return std::string(base::TrimWhitespaceASCII(generation, base::TRIM_ALL));
}

bool DeleteOlderTabHistories(const base::FilePath& dir,
                             const std::string& generation) {
  bool deleted = true;
  base::FileEnumerator files(dir, false, base::FileEnumerator::FILES,
                             base::FilePath::StringType(),
                             base::FileEnumerator::FolderSearchPolicy::MATCH_ONLY,
                             base::FileEnumerator::ErrorPolicy::STOP_ENUMERATION);
  for (base::FilePath path = files.Next(); !path.empty(); path = files.Next()) {
    std::string data;
    if (!base::ReadFileToString(path, &data)) {
      deleted = false;
      continue;
    }
    std::optional<base::DictValue> saved =
        base::JSONReader::ReadDict(data, base::JSON_PARSE_RFC);
    const std::string* written =
        saved ? saved->FindString("generation") : nullptr;
    if (!written || *written != generation) {
      deleted = base::DeleteFile(path) && deleted;
    }
  }
  return deleted && (files.GetError() == base::File::FILE_OK ||
                     files.GetError() == base::File::FILE_ERROR_NOT_FOUND);
}

}

TabHistoryPaths::TabHistoryPaths(const base::FilePath& profile)
    : profile(profile),
      files(profile.AppendASCII(kTabHistoryDir)),
      marker(profile.AppendASCII(kTabHistoryCleared)),
      note(profile.AppendASCII(kTabHistoryUncleared)) {}

std::map<base::FilePath, std::string>& TabHistoryGenerations() {
  static base::NoDestructor<std::map<base::FilePath, std::string>> generations;
  return *generations;
}

bool WriteTabHistory(base::FilePath path, std::string data) {
  base::FilePath temp = path.AddExtensionASCII("new");
  if (!base::CreateDirectory(path.DirName()) || !base::WriteFile(temp, data)) {
    return false;
  }
  if (!base::ReplaceFile(temp, path, nullptr)) {
    base::DeleteFile(temp);
    return false;
  }
  return true;
}

bool DeleteClearedTabHistories(TabHistoryPaths paths,
                               std::string generation,
                               bool again) {
  if (!base::DirectoryExists(paths.profile)) {
    return true;
  }
  const std::string marked = ReadTabHistoryGeneration(paths.marker);
  WriteTabHistory(paths.note, generation + " " + marked);
  const bool current =
      marked == generation || WriteTabHistory(paths.marker, generation);
  const bool deleted = again
                           ? DeleteOlderTabHistories(paths.files, generation)
                           : base::DeletePathRecursively(paths.files);
  return current && deleted && base::DeleteFile(paths.note);
}

std::string StartTabHistory(TabHistoryPaths paths) {
  const std::string marked = ReadTabHistoryGeneration(paths.marker);
  const std::string note = ReadTabHistoryGeneration(paths.note);
  const size_t space = note.find(' ');
  const bool unmarked =
      !note.empty() &&
      marked == (space == std::string::npos ? "" : note.substr(space + 1));
  const std::string generation = unmarked ? note.substr(0, space) : marked;
  if (!note.empty()) {
    DeleteClearedTabHistories(paths, generation, true);
  }
  return generation;
}

}
