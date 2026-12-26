// Copyright 2026 Ardia. Apache-2.0.

#ifndef CHROME_BROWSER_ARDIA_AC_TAB_HISTORY_FILES_H_
#define CHROME_BROWSER_ARDIA_AC_TAB_HISTORY_FILES_H_

#include <map>
#include <string>

#include "base/files/file_path.h"

namespace ardia {

struct TabHistoryPaths {
  explicit TabHistoryPaths(const base::FilePath& profile);
  base::FilePath profile;
  base::FilePath files;
  base::FilePath marker;
  base::FilePath note;
};

std::map<base::FilePath, std::string>& TabHistoryGenerations();

bool WriteTabHistory(base::FilePath path, std::string data);

bool DeleteClearedTabHistories(TabHistoryPaths paths,
                               std::string generation,
                               bool again);

std::string StartTabHistory(TabHistoryPaths paths);

}

#endif
