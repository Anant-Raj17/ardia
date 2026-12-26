#pragma once

#include <algorithm>
#include <cassert>
#include <cstdint>
#include <cstdio>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <set>
#include <string>
#include <utility>
#include <vector>

#define FROM_HERE 0

namespace base {

struct FilePath {
  using StringType = std::string;
  std::string path;
  FilePath AppendASCII(const std::string& name) const { return {path + "/" + name}; }
  FilePath AddExtensionASCII(const std::string& extension) const { return {path + "." + extension}; }
  FilePath DirName() const { return {path.substr(0, path.rfind('/'))}; }
  bool empty() const { return path.empty(); }
  auto operator<=>(const FilePath&) const = default;
};

struct Disk {
  std::map<std::string, std::string> files;
  std::set<std::string> stuck;
  std::set<std::string> locked;
  bool profile_exists = true;
  bool profile_goes_after_a_look = false;
};
inline Disk g_disk;

inline bool Held(const std::string& path) {
  return g_disk.stuck.contains(path) || g_disk.locked.contains(path);
}
inline bool CreateDirectory(const FilePath&) {
  g_disk.profile_exists = true;
  return true;
}
inline bool DirectoryExists(const FilePath&) {
  const bool exists = g_disk.profile_exists;
  if (std::exchange(g_disk.profile_goes_after_a_look, false)) {
    g_disk = {};
    g_disk.profile_exists = false;
  }
  return exists;
}
inline bool WriteFile(const FilePath& path, const std::string& data) {
  if (!g_disk.profile_exists) {
    return false;
  }
  g_disk.files[path.path] = data;
  return true;
}
inline bool DeleteFile(const FilePath& path) {
  if (!g_disk.files.contains(path.path)) {
    return true;
  }
  return !Held(path.path) && g_disk.files.erase(path.path);
}
inline bool ReplaceFile(const FilePath& from, const FilePath& to, void*) {
  if (Held(to.path)) {
    return false;
  }
  g_disk.files[to.path] = g_disk.files[from.path];
  g_disk.files.erase(from.path);
  return true;
}
inline bool ReadFileToString(const FilePath& path, std::string* data) {
  auto found = g_disk.files.find(path.path);
  if (found == g_disk.files.end() || g_disk.locked.contains(path.path)) {
    return false;
  }
  *data = found->second;
  return true;
}
inline bool ReadFileToStringWithMaxSize(const FilePath& path, std::string* data, size_t) {
  return ReadFileToString(path, data);
}
inline std::vector<FilePath> FilesIn(const FilePath& dir) {
  std::vector<FilePath> found;
  for (const auto& [path, data] : g_disk.files) {
    if (path.starts_with(dir.path + "/")) {
      found.push_back({path});
    }
  }
  return found;
}
inline bool DeletePathRecursively(const FilePath& dir) {
  for (const FilePath& path : FilesIn(dir)) {
    if (!DeleteFile(path)) {
      return false;
    }
  }
  return true;
}

enum TrimPositions { TRIM_ALL };
inline std::string TrimWhitespaceASCII(const std::string& text, TrimPositions) {
  const size_t first = text.find_first_not_of(" \n");
  return first == std::string::npos ? "" : text.substr(first, text.find_last_not_of(" \n") - first + 1);
}

inline bool PathExists(const FilePath& path) {
  return g_disk.files.contains(path.path);
}
inline bool StringToInt64(const std::string& text, int64_t* number) {
  *number = std::stoll(text);
  return true;
}
inline std::string NumberToString(int64_t number) {
  return std::to_string(number);
}
inline int64_t g_now = 0;
struct Time {
  static Time Now() { return {}; }
  Time ToDeltaSinceWindowsEpoch() const { return *this; }
  int64_t InMicroseconds() const { return g_now; }
};

struct File {
  enum Error { FILE_OK, FILE_ERROR_NOT_FOUND };
};
class FileEnumerator {
 public:
  enum FileType { FILES };
  enum class FolderSearchPolicy { MATCH_ONLY };
  enum class ErrorPolicy { STOP_ENUMERATION };
  FileEnumerator(const FilePath& dir, bool, int, const std::string&, FolderSearchPolicy, ErrorPolicy) : files_(FilesIn(dir)) {}
  FilePath Next() { return at_ < files_.size() ? files_[at_++] : FilePath(); }
  File::Error GetError() const { return files_.empty() ? File::FILE_ERROR_NOT_FOUND : File::FILE_OK; }

 private:
  std::vector<FilePath> files_;
  size_t at_ = 0;
};

struct DictValue {
  std::string generation;
  const std::string* FindString(const std::string& key) const { return key == "generation" ? &generation : nullptr; }
};
constexpr int JSON_PARSE_RFC = 0;
struct JSONReader {
  static std::optional<DictValue> ReadDict(const std::string& data, int) {
    const size_t end = data.find('|');
    return end == std::string::npos ? std::nullopt : std::optional<DictValue>({data.substr(0, end)});
  }
};

template <typename T>
class NoDestructor {
 public:
  NoDestructor() = default;
  explicit NoDestructor(T value) : value_(std::move(value)) {}
  T& operator*() { return value_; }

 private:
  T value_;
};

struct TimeDelta {
  int minutes = 0;
  bool is_positive() const { return minutes > 0; }
};
inline TimeDelta operator*(int times, TimeDelta delta) {
  return {times * delta.minutes};
}
inline TimeDelta Minutes(int minutes) {
  return {minutes};
}

template <typename F, typename... Bound>
auto BindOnce(F function, Bound... bound) {
  return [function, ... bound = std::move(bound)](auto... args) mutable { return function(std::move(bound)..., args...); };
}

template <typename Signature>
using OnceCallback = std::function<Signature>;
template <typename Signature>
using FunctionRef = std::function<Signature>;

struct SequencedTaskRunner {
  static SequencedTaskRunner* GetCurrentDefault() {
    static SequencedTaskRunner runner;
    return &runner;
  }
  template <typename Task, typename Reply>
  void PostTaskAndReplyWithResult(int, Task task, Reply reply) {
    reply(task());
  }
  template <typename Task>
  void PostDelayedTask(int, Task task, TimeDelta wait) {
    delayed.push_back({wait.minutes, std::make_shared<Task>(std::move(task)) | Call()});
  }
  struct Call {
    template <typename Task>
    friend std::function<void()> operator|(std::shared_ptr<Task> task, Call) {
      return [task] { (*task)(); };
    }
  };
  std::vector<std::pair<int, std::function<void()>>> delayed;
};

struct MayBlock {};
enum class TaskPriority { USER_VISIBLE };
enum class TaskShutdownBehavior { BLOCK_SHUTDOWN };
struct TaskTraits {
  TaskTraits(MayBlock, TaskPriority, TaskShutdownBehavior) {}
};
struct ThreadPool {
  static SequencedTaskRunner* CreateSequencedTaskRunner(TaskTraits) { return SequencedTaskRunner::GetCurrentDefault(); }
};

}

template <typename T>
using scoped_refptr = T*;
