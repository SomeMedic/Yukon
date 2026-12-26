#ifndef YUKON_DESKTOP_AC_DESKTOP_PIP_H_
#define YUKON_DESKTOP_AC_DESKTOP_PIP_H_

#include <vector>

#include "content/public/browser/media_player_id.h"

namespace content {
class WebContents;

struct YukonLinuxPictureInPictureCandidate {
  MediaPlayerId id;
  bool playing = false;
  bool muted = false;
};

std::vector<YukonLinuxPictureInPictureCandidate>
YukonLinuxPictureInPictureCandidates(WebContents* contents);
bool YukonLinuxRequestPictureInPicture(WebContents* contents,
                                     const MediaPlayerId& id);
}

#endif
