#ifndef YUKON_WIN_RENDERER_EFFICIENCY_H_
#define YUKON_WIN_RENDERER_EFFICIENCY_H_

#include "base/values.h"

namespace content {
class WebContents;
}

namespace yukon_win {

void StartRendererEfficiency();
void NoteTabHiddenForEfficiency(content::WebContents* contents);
base::DictValue TakeRendererEfficiencyCounts();
base::DictValue RendererEfficiencyOf(content::WebContents* contents);

}

#endif
