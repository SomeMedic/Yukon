#ifndef YUKON_CORE_AC_CONTEXT_MENU_LEARNED_WORD_H_
#define YUKON_CORE_AC_CONTEXT_MENU_LEARNED_WORD_H_

#include <string>

#include "base/functional/callback_forward.h"

namespace yukoncore {

void AskForLearnedWord(const std::u16string& word,
                       base::OnceCallback<void(bool learned)> callback);

}

#endif
