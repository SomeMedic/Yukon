// Copyright 2026 Yukon. Apache-2.0.

#include <optional>
#include <string>
#include <utility>

#include "base/functional/bind.h"
#include "base/functional/callback.h"
#include "base/values.h"
#include "chrome/browser/yukon/ac_container_partitions.h"
#include "chrome/browser/yukon/ac_engine.h"

namespace {

void SendOk(yukon::Reply reply, bool ok) {
  reply.Send(base::DictValue().Set("ok", ok));
}

}

AC_PROFILE_CALL(ac_container_clear) {
  const std::string container = call.String("container");
  if (yukon::ContainerPartitionDomain(container).empty()) {
    return call.TakeReply().Error("invalid container");
  }
  const base::ListValue* types = call.args().FindList("types");
  const std::optional<yukon::ContainerClearRequest> request =
      types ? yukon::ContainerClearRequestFrom(*types, call.Double("since"),
                                               call.Double("until"),
                                               call.String("origin"))
            : std::nullopt;
  if (!request) {
    return call.TakeReply().Error("bad container clear request");
  }
  yukon::ClearContainer(call.profile(), container, *request,
                        base::BindOnce(&SendOk, call.TakeReply()));
}

AC_PROFILE_CALL(ac_container_delete) {
  const std::string container = call.String("container");
  if (yukon::ContainerPartitionDomain(container).empty()) {
    return call.TakeReply().Error("invalid container");
  }
  yukon::DeleteContainerPartition(call.profile(), container,
                                  base::BindOnce(&SendOk, call.TakeReply()));
}
