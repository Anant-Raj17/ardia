#include "chrome/browser/ardia/ac_ipc_host.cc"

#include <iostream>
#include <set>

namespace {

#define EXPECT(condition)                                                                  \
  do {                                                                                     \
    if (!(condition)) {                                                                    \
      std::cerr << __LINE__ << ": " << #condition << " after \"" << steps << "\"\n";       \
      std::exit(1);                                                                        \
    }                                                                                      \
  } while (false)

std::string Little(uint64_t value, size_t bytes) {
  std::string out;
  for (size_t i = 0; i < bytes; ++i) out.push_back(static_cast<char>(value >> (8 * i)));
  return out;
}

std::string Framed(int kind, const std::string& payload) {
  return "AE\x01" + Little(kind, 1) + Little(payload.size(), 4) + payload;
}

std::string Command(uint64_t seq, int command, uint64_t tab, const std::string& rest = "") {
  return Framed(2, Little(seq, 8) + Little(command, 1) + Little(tab, 8) + rest);
}

std::string Navigate(uint64_t seq, uint64_t tab, const std::string& url) {
  return Command(seq, 1, tab, Little(url.size(), 4) + url);
}

std::string Commands() {
  return Navigate(1, 1, "https://a/") + Command(2, 2, 1, Little(10, 4) + Little(10, 4) + Little(0x3f800000, 4)) +
         Command(3, 3, 1) + Navigate(4, 2, "https://b/");
}

struct Run {
  fake::World world;
  std::unique_ptr<ardia::IpcHost> host;
  std::string steps;
  int quits = 0;
  int commits = 0;
  bool terminated = false;
  int created_at_stop = -1;
  int loads_at_stop = -1;

  Run(const std::string& input, const std::string& todo) {
    fake::world = &world;
    world.input = input;
    host = std::make_unique<ardia::IpcHost>(7, base::File(0), base::File(0), [this] { ++quits; });
    host->Start();
    Check();
    for (const char step : todo) {
      Do(step);
      Check();
    }
  }

  ~Run() {
    host.reset();
    fake::world = nullptr;
  }

  fake::Queue& reader() { return *world.runners.at(0); }
  fake::Queue& writer() { return *world.runners.at(1); }

  static void Next(fake::Queue& queue) {
    const auto task = std::move(queue.front());
    queue.pop_front();
    task();
  }

  std::string Choices() {
    std::string choices;
    if (!reader().empty()) choices += 'r';
    if (!world.ui.empty()) choices += 'u';
    if (!writer().empty()) choices += 'w';
    if (!world.live.empty() && commits < 3) choices += 'c';
    if (!terminated) choices += 't';
    return choices;
  }

  void Do(char step) {
    steps += step;
    if (step == 'r') Next(reader());
    if (step == 'u') Next(world.ui);
    if (step == 'w') Next(writer());
    if (step == 'c') {
      ++commits;
      content::WebContents* page = world.live.front();
      content::NavigationHandle navigation(page->controller.url);
      page->observer->DidFinishNavigation(&navigation);
    }
    if (step == 't') {
      terminated = true;
      world.terminating();
    }
  }

  void Check() {
    EXPECT(reader().size() + world.ui.size() <= 1);
    EXPECT(quits <= 1);
    if (quits == 0 && !terminated) return;
    if (created_at_stop < 0) {
      created_at_stop = world.created;
      loads_at_stop = world.loads;
    }
    EXPECT(world.live.empty());
    EXPECT(world.created == created_at_stop && world.loads == loads_at_stop);
  }

  std::string Key() {
    std::string key = std::to_string(reader().size()) + "," + std::to_string(world.ui.size()) + "," +
                      std::to_string(writer().size()) + "," + std::to_string(world.read) + "," +
                      std::to_string(world.loads) + "," + std::to_string(world.live.size()) + "," +
                      std::to_string(quits) + "," + std::to_string(terminated) + "," + std::to_string(commits) + ",";
    while (!writer().empty()) Next(writer());
    return key + world.output;
  }

  void CheckReplies() {
    uint64_t acknowledged = 0;
    bool ready = false;
    for (std::string_view rest = world.output; !rest.empty();) {
      const auto header = ardia::ipc::DecodeHeader(rest.substr(0, 8));
      EXPECT(header && rest.size() >= 8 + header->payload_len);
      const std::string_view payload = rest.substr(8, header->payload_len);
      EXPECT(payload.substr(0, 8) == Little(7, 8));
      EXPECT(ready == (header->kind != 1));
      ready = true;
      if (header->kind == 3) EXPECT(payload.substr(8) == Little(++acknowledged, 8));
      if (header->kind == 4) {
        const bool closed_tab = payload.substr(8, 8) == Little(1, 8);
        EXPECT(!closed_tab || acknowledged < 3);
      }
      rest.remove_prefix(8 + header->payload_len);
    }
    EXPECT(ready);
  }
};

size_t EveryOrderKeepsTheRules(const std::string& ending) {
  const std::string input = Commands() + ending;
  std::set<std::string> seen;
  std::deque<std::string> todo = {""};
  int finished = 0;
  while (!todo.empty()) {
    const std::string steps = todo.front();
    todo.pop_front();
    Run run(input, steps);
    const std::string choices = run.Choices();
    if (choices.find_first_of("ru") == std::string::npos) {
      ++finished;
      EXPECT(run.terminated || run.quits == 1);
    }
    if (!seen.insert(run.Key()).second) continue;
    run.CheckReplies();
    for (const char choice : choices) todo.push_back(steps + choice);
  }
  const std::string steps = "every order";
  EXPECT(finished > 0 && seen.size() > 100);
  return seen.size();
}

}

int main() {
  size_t states = 0;
  for (const std::string& ending : {std::string(), Framed(3, ""), std::string("AE\x01"), std::string("XX\x01\x01\0\0\0\0", 8)}) {
    states += EveryOrderKeepsTheRules(ending);
  }
  std::cout << "ipc host scenarios passed over " << states << " states\n";
  return 0;
}
