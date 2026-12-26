#include "chrome/browser/ardia/ac_tab_history_files.h"
#include "fake_base.h"

using namespace ardia;

namespace {

const base::FilePath kProfile = {"profile"};
const std::string kFolder = "profile/Ardia Tab History";
const std::string kFirst = kFolder + "/first";
const std::string kSecond = kFolder + "/second";
const std::string kMarker = "profile/Ardia Tab History Cleared";
const std::string kNote = "profile/Ardia Tab History Uncleared";

struct World {
  World() {
    base::g_disk = {};
    base::g_now = 0;
    TabHistoryGenerations().clear();
    Restart();
  }

  std::optional<std::string> Generation() const {
    auto known = TabHistoryGenerations().find(kProfile);
    return known == TabHistoryGenerations().end() ? std::nullopt : std::optional(known->second);
  }

  void Restart() {
    auto note = base::g_disk.files.find(kNote);
    left_without_a_note |= OldFileLeft(false) && (note == base::g_disk.files.end() || note->second != last_clear);
    Later().clear();
    TabHistoryGenerations().clear();
    LoadTabHistoryGeneration(kProfile, base::TimeDelta());
  }

  void Clear() {
    kept.clear();
    left_without_a_note = false;
    cleared_at = ++base::g_now;
    std::string& last = TabHistoryGenerations()[kProfile];
    last = last_clear = NextTabHistoryGeneration(last);
    unrecorded = base::Held(kMarker) && base::Held(kNote);
    ClearTabHistory(kProfile, last_clear, base::TimeDelta());
  }

  void Save() {
    ++base::g_now;
    if (!Generation()) {
      return;
    }
    for (const std::string& path : {kFirst, kSecond}) {
      const std::string data = *Generation() + "|" + std::to_string(base::g_now);
      if (WriteTabHistory({path}, data)) {
        kept[path] = data;
      }
    }
  }

  void Retry() {
    for (auto& [wait, task] : std::exchange(Later(), {})) {
      task();
    }
    if (!base::Held(kMarker) || !base::Held(kNote)) {
      unrecorded = false;
    }
  }

  bool OldFileLeft(bool counts) const {
    return std::ranges::any_of(base::FilesIn({kFolder}), [&](const base::FilePath& path) {
      const std::string& data = base::g_disk.files.at(path.path);
      const size_t end = data.find('|');
      return std::stoi(data.substr(end + 1)) < cleared_at && (!counts || data.substr(0, end) == Generation());
    });
  }

  void CheckNewFilesAreThere(const std::string& steps) const {
    for (const auto& [path, data] : kept) {
      if (!base::g_disk.files.contains(path)) {
        std::fprintf(stderr, "a new file was deleted: %s\n", steps.c_str());
        assert(false);
      }
    }
  }

  void Check(const std::string& steps) const {
    for (const auto& [path, data] : kept) {
      auto found = base::g_disk.files.find(path);
      if (found == base::g_disk.files.end() || found->second != data || (Generation() && !data.starts_with(*Generation() + "|"))) {
        std::fprintf(stderr, "a new file was lost: %s\n", steps.c_str());
        assert(false);
      }
    }
    if (OldFileLeft(true)) {
      std::fprintf(stderr, "a cleared file still counts: %s\n", steps.c_str());
      assert(false);
    }
  }

  void CheckAllGone(const std::string& steps) const {
    Check(steps);
    if (!Generation() || !Later().empty() || (!left_without_a_note && (OldFileLeft(false) || base::g_disk.files.contains(kNote)))) {
      std::fprintf(stderr, "a cleared file is still there: %s\n", steps.c_str());
      assert(false);
    }
  }

  static std::vector<std::pair<int, std::function<void()>>>& Later() { return base::SequencedTaskRunner::GetCurrentDefault()->delayed; }

  std::map<std::string, std::string> kept;
  std::string last_clear;
  int64_t cleared_at = 0;
  bool unrecorded = false;
  bool left_without_a_note = false;
};

void Toggle(std::set<std::string>& held, const std::string& path) {
  if (!held.erase(path)) {
    held.insert(path);
  }
}

void EveryOrderOfSavesClearsRestartsAndFailures() {
  constexpr int kLength = 5;
  const std::string kSteps = "scrtdlmnMN";
  size_t orders = 1;
  for (int i = 0; i < kLength; ++i) {
    orders *= kSteps.size();
  }
  for (size_t order = 0; order < orders; ++order) {
    World world;
    std::string steps;
    bool forgotten = false;
    size_t rest = order;
    for (int i = 0; i < kLength && !forgotten; ++i, rest /= kSteps.size()) {
      const char step = kSteps[rest % kSteps.size()];
      steps += step;
      switch (step) {
        case 's': world.Save(); break;
        case 'c': world.Clear(); break;
        case 'r':
          forgotten = world.unrecorded;
          world.Restart();
          world.CheckNewFilesAreThere(steps);
          break;
        case 't': world.Retry(); break;
        case 'd': Toggle(base::g_disk.stuck, kFirst); break;
        case 'l': Toggle(base::g_disk.locked, kFirst); break;
        case 'm': Toggle(base::g_disk.stuck, kMarker); break;
        case 'n': Toggle(base::g_disk.stuck, kNote); break;
        case 'M': Toggle(base::g_disk.locked, kMarker); break;
        case 'N': Toggle(base::g_disk.locked, kNote); break;
      }
      if (!forgotten) {
        world.Check(steps);
      }
    }
    if (forgotten) {
      continue;
    }
    base::g_disk.stuck.clear();
    base::g_disk.locked.clear();
    for (int tries = 0; tries < 3; ++tries) {
      world.Retry();
    }
    world.CheckAllGone(steps + " freed, tried again");
    world.Restart();
    world.CheckAllGone(steps + " freed, restarted");
  }
}

void ACountFromBeforeNumbersIsOlderThanAnyClear() {
  World world;
  base::g_disk.files = {{kMarker, "18446744073709551615"}, {kFirst, "18446744073709551615|0"}};
  world.Restart();
  assert(world.Generation() == "18446744073709551615" && world.OldFileLeft(false) == false);
  base::g_disk.stuck = {kFirst, kMarker};
  world.Clear();
  world.Restart();
  assert(world.Generation() == world.last_clear && world.OldFileLeft(false) && !world.OldFileLeft(true));
}

void AFileThatStayedGoesWithTheNextTryOrTheNextStart() {
  for (bool restart : {false, true}) {
    World world;
    world.Save();
    base::g_disk.stuck.insert(kFirst);
    world.Clear();
    assert(base::g_disk.files.contains(kFirst) && base::g_disk.files.contains(kNote));
    base::g_disk.stuck.clear();
    restart ? world.Restart() : world.Retry();
    assert(!base::g_disk.files.contains(kFirst) && !base::g_disk.files.contains(kNote));
  }
}

void ItWaitsLongerEachTimeAndANewerClearTakesOver() {
  World world;
  world.Save();
  base::g_disk.stuck.insert(kFirst);
  world.Clear();
  for (int wait : {1, 2, 4, 8}) {
    assert(World::Later().size() == 1 && World::Later()[0].first == wait);
    world.Retry();
  }
  world.Clear();
  assert(World::Later().size() == 2);
  world.Retry();
  assert(World::Later().size() == 1 && World::Later()[0].first == 2);
}

void ADeletedProfileIsNotBroughtBack() {
  for (bool while_it_tries : {false, true}) {
    World world;
    world.Save();
    base::g_disk.stuck.insert(kFirst);
    world.Clear();
    if (while_it_tries) {
      base::g_disk.profile_goes_after_a_look = true;
    } else {
      base::g_disk = {};
      base::g_disk.profile_exists = false;
    }
    world.Retry();
    world.Retry();
    assert(!base::g_disk.profile_exists && base::g_disk.files.empty() && World::Later().empty());
  }
}

void NewFilesShowALaterClearThatCouldNotBeWritten() {
  for (bool unreadable : {false, true}) {
    World world;
    world.Save();
    base::g_disk.stuck.insert(kFirst);
    world.Clear();
    base::g_disk.stuck = {kMarker, kNote};
    world.Clear();
    world.Save();
    if (unreadable) {
      base::g_disk.locked = {kFirst, kSecond};
    }
    world.Restart();
    assert(unreadable || (world.Generation() == world.last_clear && !world.OldFileLeft(true)));
    base::g_disk.stuck.clear();
    base::g_disk.locked.clear();
    world.Retry();
    world.CheckNewFilesAreThere("a later clear");
  }
}

}

int main() {
  EveryOrderOfSavesClearsRestartsAndFailures();
  ACountFromBeforeNumbersIsOlderThanAnyClear();
  AFileThatStayedGoesWithTheNextTryOrTheNextStart();
  ItWaitsLongerEachTimeAndANewerClearTakesOver();
  ADeletedProfileIsNotBroughtBack();
  NewFilesShowALaterClearThatCouldNotBeWritten();
  std::puts("cleared tab histories scenarios passed");
}
