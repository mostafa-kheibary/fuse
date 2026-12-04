---@meta

---@class cms.JobSpec
---@field id string
---@field schedule string           5-field cron expression, UTC
---@field handler fun()

---Needs `jobs.register`.
---@class cms.jobs
local jobs = {}
---@param spec cms.JobSpec
function jobs.register(spec) end
