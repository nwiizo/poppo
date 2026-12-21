-- One read-only query per session. Rex gets the session ID via -s.
local result = assert(rex.session.list_blocks{})
for _, pane in ipairs(result.blocks) do
    if pane.creator_name == "com.superlogical.terminal" and pane.block_id:match("^block:[%w%-]+$") then
        pane.poppo_status = assert(rex.block.call(pane.creator_name, "program_status", {block_id = pane.block_id}))
    end
end
return result
