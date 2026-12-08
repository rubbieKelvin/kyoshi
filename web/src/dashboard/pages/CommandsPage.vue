<script setup lang="ts">
import { ref } from "vue";
import { Plus, Trash2 } from "lucide-vue-next";
import { useDashboard } from "@/shared/socket";
import type { CommandInfo, Role } from "@/shared/types";
import Badge from "@/components/ui/Badge.vue";
import Button from "@/components/ui/Button.vue";
import Card from "@/components/ui/Card.vue";
import CardContent from "@/components/ui/CardContent.vue";
import CardDescription from "@/components/ui/CardDescription.vue";
import CardHeader from "@/components/ui/CardHeader.vue";
import CardTitle from "@/components/ui/CardTitle.vue";
import Dialog from "@/components/ui/Dialog.vue";
import Input from "@/components/ui/Input.vue";
import Select from "@/components/ui/Select.vue";
import Switch from "@/components/ui/Switch.vue";

const { state, sendCommand } = useDashboard();

const addOpen = ref(false);
const newName = ref("");
const newPermission = ref<Role>("everyone");
const newReply = ref("");
const newUserCd = ref(5);
const newGlobalCd = ref(0);

const toggleEnabled = (cmd: CommandInfo, enabled: boolean) =>
  sendCommand({ type: "update_command", name: cmd.name, patch: { enabled } });

const updatePermission = (cmd: CommandInfo, permission: Role) =>
  sendCommand({ type: "update_command", name: cmd.name, patch: { permission } });

const updateCooldown = (cmd: CommandInfo, user_cooldown_secs: number, global_cooldown_secs: number) =>
  sendCommand({
    type: "update_command",
    name: cmd.name,
    patch: { user_cooldown_secs, global_cooldown_secs },
  });

const updateReply = (cmd: CommandInfo, text: string) =>
  sendCommand({
    type: "update_command",
    name: cmd.name,
    patch: { actions: [{ type: "reply", text }] },
  });

const createCustom = async () => {
  const name = newName.value.trim().replace(/^!/, "");
  const reply = newReply.value.trim();
  if (!name || !reply) return;
  await sendCommand({
    type: "add_custom_command",
    spec: {
      name,
      aliases: [],
      permission: newPermission.value,
      user_cooldown_secs: Number(newUserCd.value) || 0,
      global_cooldown_secs: Number(newGlobalCd.value) || 0,
      actions: [{ type: "reply", text: reply }],
    },
  });
  newName.value = "";
  newReply.value = "";
  addOpen.value = false;
};
</script>

<template>
  <div class="space-y-6">
    <div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
      <div>
        <h1 class="text-xl font-semibold">Chat Commands</h1>
        <p class="text-sm text-muted-foreground">Configure built-in and custom !commands</p>
      </div>
      <Button class="self-start sm:self-auto" @click="addOpen = true">
        <Plus class="size-4" />
        New Command
      </Button>
    </div>

    <div class="grid gap-4">
      <Card v-for="cmd in state.commands" :key="cmd.name">
        <CardHeader class="flex flex-row items-start justify-between gap-4 pb-3">
          <div>
            <div class="flex items-center gap-2">
              <CardTitle class="font-mono text-base">!{{ cmd.name }}</CardTitle>
              <Badge :variant="cmd.builtin ? 'secondary' : 'default'">
                {{ cmd.builtin ? "Built-in" : "Custom" }}
              </Badge>
            </div>
            <CardDescription v-if="cmd.description" class="mt-1">{{ cmd.description }}</CardDescription>
          </div>
          <div class="flex items-center gap-2">
            <Switch :model-value="cmd.enabled" @update:model-value="(val) => toggleEnabled(cmd, val)" />
            <Button
              v-if="!cmd.builtin"
              size="icon"
              variant="ghost"
              class="h-8 w-8 text-red-400"
              @click="sendCommand({ type: 'delete_custom_command', name: cmd.name })"
            >
              <Trash2 class="size-4" />
            </Button>
          </div>
        </CardHeader>

        <CardContent class="grid gap-3 sm:grid-cols-4">
          <div class="space-y-1">
            <label class="text-xs text-muted-foreground">Permission</label>
            <Select
              :model-value="cmd.permission"
              @update:model-value="(val) => updatePermission(cmd, val as Role)"
            >
              <option value="everyone">Everyone</option>
              <option value="member">Member</option>
              <option value="moderator">Moderator</option>
              <option value="owner">Owner</option>
            </Select>
          </div>

          <div class="space-y-1">
            <label class="text-xs text-muted-foreground">User Cooldown (s)</label>
            <Input
              type="number"
              min="0"
              :model-value="cmd.user_cooldown_secs"
              @change="
                (e: Event) =>
                  updateCooldown(cmd, Number((e.target as HTMLInputElement).value), cmd.global_cooldown_secs)
              "
            />
          </div>

          <div class="space-y-1">
            <label class="text-xs text-muted-foreground">Global Cooldown (s)</label>
            <Input
              type="number"
              min="0"
              :model-value="cmd.global_cooldown_secs"
              @change="
                (e: Event) =>
                  updateCooldown(cmd, cmd.user_cooldown_secs, Number((e.target as HTMLInputElement).value))
              "
            />
          </div>

          <div v-if="!cmd.builtin && cmd.actions[0]?.type === 'reply'" class="space-y-1 sm:col-span-4">
            <label class="text-xs text-muted-foreground">Reply Text</label>
            <Input
              :model-value="cmd.actions[0].text"
              @change="(e: Event) => updateReply(cmd, (e.target as HTMLInputElement).value)"
            />
          </div>
        </CardContent>
      </Card>
    </div>

    <Dialog v-model:open="addOpen" title="New Custom Command" description="Create a custom !command reply.">
      <form class="space-y-4" @submit.prevent="createCustom">
        <div class="space-y-1.5">
          <label class="text-xs font-medium text-muted-foreground">Command Name (without !)</label>
          <Input v-model="newName" placeholder="discord" required />
        </div>
        <div class="space-y-1.5">
          <label class="text-xs font-medium text-muted-foreground">Reply Text</label>
          <Input v-model="newReply" placeholder="Join our Discord: https://..." required />
        </div>
        <div class="grid grid-cols-1 gap-3 sm:grid-cols-3 sm:gap-2">
          <div class="space-y-1">
            <label class="text-xs text-muted-foreground">Permission</label>
            <Select v-model="newPermission">
              <option value="everyone">Everyone</option>
              <option value="member">Member</option>
              <option value="moderator">Moderator</option>
              <option value="owner">Owner</option>
            </Select>
          </div>
          <div class="space-y-1">
            <label class="text-xs text-muted-foreground">User CD (s)</label>
            <Input v-model="newUserCd" type="number" min="0" />
          </div>
          <div class="space-y-1">
            <label class="text-xs text-muted-foreground">Global CD (s)</label>
            <Input v-model="newGlobalCd" type="number" min="0" />
          </div>
        </div>
        <div class="flex justify-end gap-2">
          <Button type="button" variant="outline" @click="addOpen = false">Cancel</Button>
          <Button type="submit">Create</Button>
        </div>
      </form>
    </Dialog>
  </div>
</template>
