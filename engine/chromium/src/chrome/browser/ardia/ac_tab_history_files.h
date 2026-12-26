// Copyright 2026 Ardia. Apache-2.0.

#ifndef CHROME_BROWSER_ARDIA_AC_TAB_HISTORY_FILES_H_
#define CHROME_BROWSER_ARDIA_AC_TAB_HISTORY_FILES_H_

#include <map>
#include <optional>
#include <string>

#include "base/files/file_path.h"
#include "base/memory/scoped_refptr.h"
#include "base/task/sequenced_task_runner.h"
#include "base/time/time.h"

namespace ardia {

struct TabHistoryPaths {
  explicit TabHistoryPaths(const base::FilePath& profile);
  base::FilePath profile;
  base::FilePath files;
  base::FilePath marker;
  base::FilePath note;
};

scoped_refptr<base::SequencedTaskRunner> TabHistoryFiles();

std::map<base::FilePath, std::string>& TabHistoryGenerations();

bool WriteTabHistory(base::FilePath path, std::string data);

std::string NextTabHistoryGeneration(const std::string& last);

std::optional<std::string> TabHistoryGenerationOnDisk(TabHistoryPaths paths);

void ClearTabHistory(base::FilePath dir,
                     std::string generation,
                     base::TimeDelta wait);

void LoadTabHistoryGeneration(base::FilePath dir, base::TimeDelta wait);

}

#endif
