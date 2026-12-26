// Copyright 2026 Yukon. Apache-2.0.

#ifndef YUKON_CORE_AC_WINDOWLESS_PAGE_H_
#define YUKON_CORE_AC_WINDOWLESS_PAGE_H_

namespace yukoncore {

void InstallWindowlessPageGeometry();

struct WindowlessPageTotals {
  int given = 0;
  int missed = 0;
};

WindowlessPageTotals WindowlessPagesSoFar();

}

#endif
