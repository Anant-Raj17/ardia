// Copyright 2026 Ardia. Apache-2.0.

#include "chrome/browser/ardia/ac_tab_history_files.h"

#include <algorithm>
#include <cstdint>
#include <optional>
#include <string>
#include <utility>

#include "base/files/file.h"
#include "base/files/file_enumerator.h"
#include "base/files/file_util.h"
#include "base/functional/bind.h"
#include "base/functional/callback.h"
#include "base/functional/function_ref.h"
#include "base/json/json_reader.h"
#include "base/no_destructor.h"
#include "base/strings/string_number_conversions.h"
#include "base/strings/string_util.h"
#include "base/task/thread_pool.h"
#include "base/values.h"

namespace ardia {

namespace {

constexpr char kTabHistoryDir[] = "Ardia Tab History";
constexpr char kTabHistoryCleared[] = "Ardia Tab History Cleared";
constexpr char kTabHistoryUncleared[] = "Ardia Tab History Uncleared";

std::optional<std::string> ReadTabHistoryGeneration(
    const base::FilePath& path) {
  std::string generation;
  if (!base::ReadFileToStringWithMaxSize(path, &generation, 64) &&
      generation.empty() && base::PathExists(path)) {
    return std::nullopt;
  }
  return std::string(base::TrimWhitespaceASCII(generation, base::TRIM_ALL));
}

int64_t ClearNumber(const std::string& generation) {
  int64_t number = 0;
  return generation.starts_with('c') &&
                 base::StringToInt64(generation.substr(1), &number)
             ? number
             : 0;
}

bool ReplaceTabHistoryFile(const base::FilePath& path,
                           const std::string& data) {
  const base::FilePath temp = path.AddExtensionASCII("new");
  if (!base::WriteFile(temp, data)) {
    return false;
  }
  if (!base::ReplaceFile(temp, path, nullptr)) {
    base::DeleteFile(temp);
    return false;
  }
  return true;
}

bool VisitTabHistories(
    const base::FilePath& dir,
    base::FunctionRef<bool(const base::FilePath&, const std::string&)> visit) {
  bool visited = true;
  base::FileEnumerator files(dir, false, base::FileEnumerator::FILES,
                             base::FilePath::StringType(),
                             base::FileEnumerator::FolderSearchPolicy::MATCH_ONLY,
                             base::FileEnumerator::ErrorPolicy::STOP_ENUMERATION);
  for (base::FilePath path = files.Next(); !path.empty(); path = files.Next()) {
    std::string data;
    if (!base::ReadFileToString(path, &data)) {
      visited = false;
      continue;
    }
    std::optional<base::DictValue> saved =
        base::JSONReader::ReadDict(data, base::JSON_PARSE_RFC);
    const std::string* written =
        saved ? saved->FindString("generation") : nullptr;
    visited = visit(path, written ? *written : std::string()) && visited;
  }
  return visited && (files.GetError() == base::File::FILE_OK ||
                     files.GetError() == base::File::FILE_ERROR_NOT_FOUND);
}

bool DeleteOlderTabHistories(const base::FilePath& dir,
                             const std::string& generation) {
  return VisitTabHistories(
      dir, [&](const base::FilePath& path, const std::string& written) {
        return written == generation ||
               ClearNumber(written) > ClearNumber(generation) ||
               base::DeleteFile(path);
      });
}

void AfterTabHistoryWait(base::TimeDelta wait,
                         base::OnceCallback<void(base::TimeDelta)> then) {
  const base::TimeDelta next = wait.is_positive() ? 2 * wait : base::Minutes(1);
  base::SequencedTaskRunner::GetCurrentDefault()->PostDelayedTask(
      FROM_HERE, base::BindOnce(std::move(then), next), next);
}

struct StartedTabHistory {
  std::optional<std::string> generation;
  bool cleared = false;
};

bool DeleteClearedTabHistories(TabHistoryPaths paths,
                               std::string generation,
                               bool again) {
  if (!base::DirectoryExists(paths.profile)) {
    return true;
  }
  ReplaceTabHistoryFile(paths.note, generation);
  const bool current = ReadTabHistoryGeneration(paths.marker) == generation ||
                       ReplaceTabHistoryFile(paths.marker, generation);
  const bool deleted = again
                           ? DeleteOlderTabHistories(paths.files, generation)
                           : base::DeletePathRecursively(paths.files);
  return current && deleted && base::DeleteFile(paths.note);
}

StartedTabHistory StartTabHistory(TabHistoryPaths paths) {
  std::optional<std::string> generation = TabHistoryGenerationOnDisk(paths);
  if (!generation || !base::PathExists(paths.note)) {
    return {generation, generation.has_value()};
  }
  VisitTabHistories(
      paths.files, [&](const base::FilePath&, const std::string& written) {
        if (ClearNumber(written) > ClearNumber(*generation)) {
          generation = written;
        }
        return true;
      });
  return {generation, DeleteClearedTabHistories(paths, *generation, true)};
}

}

TabHistoryPaths::TabHistoryPaths(const base::FilePath& profile)
    : profile(profile),
      files(profile.AppendASCII(kTabHistoryDir)),
      marker(profile.AppendASCII(kTabHistoryCleared)),
      note(profile.AppendASCII(kTabHistoryUncleared)) {}

scoped_refptr<base::SequencedTaskRunner> TabHistoryFiles() {
  static base::NoDestructor<scoped_refptr<base::SequencedTaskRunner>> runner(
      base::ThreadPool::CreateSequencedTaskRunner(
          {base::MayBlock(), base::TaskPriority::USER_VISIBLE,
           base::TaskShutdownBehavior::BLOCK_SHUTDOWN}));
  return *runner;
}

std::map<base::FilePath, std::string>& TabHistoryGenerations() {
  static base::NoDestructor<std::map<base::FilePath, std::string>> generations;
  return *generations;
}

bool WriteTabHistory(base::FilePath path, std::string data) {
  return base::CreateDirectory(path.DirName()) &&
         ReplaceTabHistoryFile(path, data);
}

std::string NextTabHistoryGeneration(const std::string& last) {
  const int64_t now =
      base::Time::Now().ToDeltaSinceWindowsEpoch().InMicroseconds();
  return "c" + base::NumberToString(std::max(now, ClearNumber(last) + 1));
}

std::optional<std::string> TabHistoryGenerationOnDisk(TabHistoryPaths paths) {
  const std::optional<std::string> marker =
      ReadTabHistoryGeneration(paths.marker);
  const std::optional<std::string> note = ReadTabHistoryGeneration(paths.note);
  if (!marker || !note) {
    return std::nullopt;
  }
  return ClearNumber(*note) > ClearNumber(*marker) ? note : marker;
}

void ClearTabHistory(base::FilePath dir,
                     std::string generation,
                     base::TimeDelta wait) {
  if (TabHistoryGenerations()[dir] != generation) {
    return;
  }
  TabHistoryFiles()->PostTaskAndReplyWithResult(
      FROM_HERE,
      base::BindOnce(&DeleteClearedTabHistories, TabHistoryPaths(dir),
                     generation, wait.is_positive()),
      base::BindOnce(
          [](base::FilePath dir, std::string generation, base::TimeDelta wait,
             bool deleted) {
            if (deleted) {
              return;
            }
            AfterTabHistoryWait(wait, base::BindOnce(&ClearTabHistory, dir,
                                                     generation));
          },
          dir, generation, wait));
}

void LoadTabHistoryGeneration(base::FilePath dir, base::TimeDelta wait) {
  TabHistoryFiles()->PostTaskAndReplyWithResult(
      FROM_HERE, base::BindOnce(&StartTabHistory, TabHistoryPaths(dir)),
      base::BindOnce(
          [](base::FilePath dir, base::TimeDelta wait,
             StartedTabHistory started) {
            if (!started.generation) {
              AfterTabHistoryWait(
                  wait, base::BindOnce(&LoadTabHistoryGeneration, dir));
              return;
            }
            TabHistoryGenerations().try_emplace(dir, *started.generation);
            if (!started.cleared) {
              AfterTabHistoryWait(wait, base::BindOnce(&ClearTabHistory, dir,
                                                       *started.generation));
            }
          },
          dir, wait));
}

}
