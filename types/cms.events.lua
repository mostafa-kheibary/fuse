---@meta

---Core events: user.registered, user.login, content.created, content.updated, content.published,
---media.uploaded, plugin.activated, theme.activated. Plugins may define their own (namespace them: "shop.order.created").
---@alias cms.EventName string

---@class cms.events
local events = {}
---Subscribe (needs `events.subscribe`).
---@param name cms.EventName
---@param handler fun(payload: any)
function events.on(name, handler) end
---Dispatch a custom event (needs `events.emit`).
---@param name cms.EventName
---@param payload? any
function events.emit(name, payload) end
