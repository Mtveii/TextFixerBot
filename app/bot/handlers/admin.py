from __future__ import annotations

import asyncio
import html
from datetime import UTC, datetime

from aiogram import F, Router
from aiogram.filters import Command
from aiogram.types import CallbackQuery, InlineKeyboardButton, InlineKeyboardMarkup, Message

from app.core.config import get_settings
from app.core.db import get_session_factory
from app.database import repositories as repo

router = Router()
USER_PAGE_SIZE = 8
USER_FILTERS = {
    "all": "Все",
    "premium": "Premium",
    "free": "Бесплатные",
    "banned": "Забаненные",
}


def _is_admin(telegram_id: int) -> bool:
    return telegram_id in get_settings().admin_id_set


def _admin_keyboard() -> InlineKeyboardMarkup:
    return InlineKeyboardMarkup(
        inline_keyboard=[
            [
                InlineKeyboardButton(text="Все пользователи", callback_data="admin:users:all:0"),
                InlineKeyboardButton(text="Premium", callback_data="admin:users:premium:0"),
            ],
            [
                InlineKeyboardButton(text="Бесплатные", callback_data="admin:users:free:0"),
                InlineKeyboardButton(text="Забаненные", callback_data="admin:users:banned:0"),
            ],
        ]
    )


def _users_keyboard(status: str, page: int, users) -> InlineKeyboardMarkup:
    rows = [
        [
            InlineKeyboardButton(
                text=f"{'🚫 ' if user.is_banned else '💎 ' if user.is_premium else '👤 '}{user.telegram_id}",
                callback_data=f"admin:user:{user.telegram_id}",
            )
        ]
        for user in users
    ]
    nav = []
    if page > 0:
        nav.append(
            InlineKeyboardButton(
                text="‹ Назад", callback_data=f"admin:users:{status}:{page - 1}"
            )
        )
    nav.append(
        InlineKeyboardButton(
            text=f"{USER_FILTERS[status]}", callback_data="admin:filters"
        )
    )
    nav.append(
        InlineKeyboardButton(
            text="Дальше ›", callback_data=f"admin:users:{status}:{page + 1}"
        )
    )
    rows.append(nav)
    return InlineKeyboardMarkup(inline_keyboard=rows)


async def _render_users(status: str, page: int) -> tuple[str, InlineKeyboardMarkup]:
    if status not in USER_FILTERS:
        status = "all"
    page = max(page, 0)
    factory = get_session_factory()
    async with factory() as session:
        total = await repo.count_admin_users(session, status)
        last_page = max((total - 1) // USER_PAGE_SIZE, 0)
        page = min(page, last_page)
        users = await repo.list_admin_users(
            session, status, limit=USER_PAGE_SIZE, offset=page * USER_PAGE_SIZE
        )
    if users:
        entries = []
        for user in users:
            tier = "забанен" if user.is_banned else "Premium" if user.is_premium else "бесплатный"
            entries.append(
                f"• <code>{user.telegram_id}</code> — {tier}, с {user.created_at:%d.%m.%Y}"
            )
        text = (
            f"<b>Пользователи · {html.escape(USER_FILTERS[status])}</b>\n"
            f"Найдено: {total} · Страница {page + 1}/{last_page + 1}\n\n"
            + "\n".join(entries)
            + "\n\nНажми на пользователя, чтобы открыть карточку."
        )
    else:
        text = f"<b>Пользователи · {html.escape(USER_FILTERS[status])}</b>\nСписок пока пуст."
    return text, _users_keyboard(status, page, users)


async def _render_user(telegram_id: int) -> tuple[str, InlineKeyboardMarkup] | None:
    factory = get_session_factory()
    async with factory() as session:
        user = await repo.get_user_by_tg(session, telegram_id)
        if user is None:
            return None
        stats = await repo.admin_user_stats(session, user.id)
    status = "Забанен" if user.is_banned else "Активен"
    tier = "Premium" if user.is_premium else "Бесплатный"
    reason = html.escape(user.ban_reason or "не указана")
    text = (
        f"<b>Пользователь {user.telegram_id}</b>\n"
        f"Статус: {status} · тариф: {tier}\n"
        f"Регистрация: {user.created_at:%d.%m.%Y %H:%M} UTC\n"
        f"Язык: {html.escape(user.language)} · история: {'включена' if user.save_history else 'выключена'}\n"
        f"Запросов: {stats['requests']} · избранного: {stats['favorites']}\n"
        f"Использовано сегодня: {stats['today_usage']}\n"
    )
    if user.is_banned:
        text += f"Причина бана: {reason}\n"
    actions = []
    if user.is_banned:
        actions.append(
            InlineKeyboardButton(text="Снять бан", callback_data=f"admin:unban:{telegram_id}")
        )
    else:
        actions.append(
            InlineKeyboardButton(text="Забанить", callback_data=f"admin:ban:{telegram_id}")
        )
    actions.append(
        InlineKeyboardButton(
            text="Снять Premium" if user.is_premium else "Выдать Premium",
            callback_data=f"admin:premium:{telegram_id}",
        )
    )
    return text, InlineKeyboardMarkup(
        inline_keyboard=[
            actions,
            [InlineKeyboardButton(text="← К списку", callback_data="admin:users:all:0")],
        ]
    )


@router.message(Command("broadcast"))
async def broadcast(message: Message):
    if not _is_admin(message.from_user.id):
        await message.answer("Нет доступа.")
        return
    if message.reply_to_message:
        text = (message.reply_to_message.text or message.reply_to_message.caption or "").strip()
    else:
        parts = (message.text or "").split(maxsplit=1)
        text = parts[1].strip() if len(parts) > 1 else ""
    if not text:
        await message.answer(
            "Использование: <code>/broadcast текст</code> или ответьте на сообщение командой /broadcast."
        )
        return
    factory = get_session_factory()
    async with factory() as session:
        ids = await repo.list_user_telegram_ids(session)
    sent = 0
    failed = 0
    for uid in ids:
        try:
            await message.bot.send_message(uid, text)
            sent += 1
        except Exception:
            failed += 1
        await asyncio.sleep(0.05)
    await message.answer(f"📣 Отправлено: {sent}, ошибок: {failed} (всего {len(ids)}).")


def _fmt_recent_feedback(events) -> str:
    lines = "\n".join(f"• {html.escape(e.detail[:160])}" for e in events if e.detail)
    return lines or "—"


@router.message(Command("admin"))
async def admin(message: Message):
    if not _is_admin(message.from_user.id):
        await message.answer("Нет доступа.")
        return
    import app.bot.state as state

    factory = get_session_factory()
    async with factory() as session:
        stats = await repo.stats_overview(session)
        styles = await repo.top_styles(session)
        gen = await repo.avg_gen_ms_24h(session)
        gen_n = await repo.count_events_24h(session, "gen")
        llm_n = await repo.count_events_24h(session, "llm_error")
        err_n = await repo.count_events_24h(session, "error")
        fb = await repo.recent_events(session, kind="feedback", limit=5)
        fb_n = await repo.count_events_24h(session, "feedback")
        purchase_n = await repo.count_events_24h(session, "purchase")
        await repo.prune_events(session, older_than_days=3)
    backends = ",".join(state.PROVIDER.backend_names) if state.PROVIDER else "-"
    top = "\n".join(f"• {name}: {cnt}" for name, cnt in styles) or "—"
    gen_line = f"{gen / 1000:.1f}s ({gen_n})" if gen is not None else "—"
    await message.answer(
        "📊 <b>Панель администратора</b>\n"
        f"Пользователи: {stats['users']}\n"
        f"Запросы всего: {stats['requests']}\n"
        f"Сегодня: {stats['today_requests']}\n"
        f"Избранное: {stats['favorites']}\n"
        f"LLM: {backends} (порядок: {html.escape(get_settings().llm_order)})\n\n"
        f"<b>За 24 часа</b>\n"
        f"Средняя генерация: {gen_line}\n"
        f"Ошибки LLM: {llm_n} · Ошибки приложения: {err_n}\n"
        f"Обратная связь: {fb_n} · Покупки: {purchase_n}\n\n"
        f"<b>Популярные стили</b>\n{html.escape(top)}\n\n"
        f"<b>Последние отзывы</b>\n{_fmt_recent_feedback(fb)}",
        parse_mode="HTML",
        reply_markup=_admin_keyboard(),
    )


@router.message(Command("users"))
async def users_command(message: Message):
    if not _is_admin(message.from_user.id):
        await message.answer("Нет доступа.")
        return
    args = (message.text or "").split()
    status = args[1].lower() if len(args) > 1 else "all"
    page = int(args[2]) - 1 if len(args) > 2 and args[2].isdigit() else 0
    if status not in USER_FILTERS:
        await message.answer("Фильтр: all, premium, free или banned.")
        return
    text, keyboard = await _render_users(status, page)
    await message.answer(text, parse_mode="HTML", reply_markup=keyboard)


@router.message(Command("user"))
async def user_command(message: Message):
    if not _is_admin(message.from_user.id):
        await message.answer("Нет доступа.")
        return
    args = (message.text or "").split(maxsplit=1)
    if len(args) < 2 or not args[1].strip().lstrip("-").isdigit():
        await message.answer("Использование: <code>/user telegram_id</code>")
        return
    result = await _render_user(int(args[1].strip()))
    if result is None:
        await message.answer("Пользователь не найден.")
        return
    text, keyboard = result
    await message.answer(text, parse_mode="HTML", reply_markup=keyboard)


async def _set_ban(message: Message, telegram_id: int, reason: str | None, banned: bool) -> None:
    settings = get_settings()
    if telegram_id in settings.admin_id_set:
        await message.answer("Нельзя менять статус администратора.")
        return
    factory = get_session_factory()
    async with factory() as session:
        user = await repo.get_user_by_tg(session, telegram_id)
        if user is None:
            await message.answer("Пользователь не найден. Он должен сначала запустить бота.")
            return
        if user.is_banned == banned:
            await message.answer("Пользователь уже забанен." if banned else "Пользователь не забанен.")
            return
        user.is_banned = banned
        user.ban_reason = reason[:500] if banned and reason else None
        user.banned_at = datetime.now(UTC).replace(tzinfo=None) if banned else None
        user.banned_by = message.from_user.id if banned else None
        await repo.add_event(
            session,
            "ban" if banned else "unban",
            user_id=user.id,
            detail=f"by admin {message.from_user.id}" + (f": {reason[:400]}" if banned and reason else ""),
        )
        await session.commit()
    await message.answer(f"Пользователь {telegram_id}: {'забанен' if banned else 'бан снят'}.")


@router.message(Command("ban"))
async def ban_command(message: Message):
    if not _is_admin(message.from_user.id):
        await message.answer("Нет доступа.")
        return
    args = (message.text or "").split(maxsplit=2)
    if len(args) < 2 or not args[1].lstrip("-").isdigit():
        await message.answer("Использование: <code>/ban telegram_id [причина]</code>")
        return
    await _set_ban(message, int(args[1]), args[2] if len(args) > 2 else None, True)


@router.message(Command("unban"))
async def unban_command(message: Message):
    if not _is_admin(message.from_user.id):
        await message.answer("Нет доступа.")
        return
    args = (message.text or "").split(maxsplit=1)
    if len(args) < 2 or not args[1].strip().lstrip("-").isdigit():
        await message.answer("Использование: <code>/unban telegram_id</code>")
        return
    await _set_ban(message, int(args[1].strip()), None, False)


async def _toggle_premium(message: Message, telegram_id: int, enabled: bool) -> None:
    if telegram_id in get_settings().admin_id_set:
        await message.answer("Нельзя менять тариф администратора.")
        return
    factory = get_session_factory()
    async with factory() as session:
        user = await repo.get_user_by_tg(session, telegram_id)
        if user is None:
            await message.answer("Пользователь не найден.")
            return
        user.is_premium = enabled
        await repo.add_event(
            session,
            "grant" if enabled else "revoke",
            user_id=user.id,
            detail=f"by admin {message.from_user.id}",
        )
        await session.commit()
    await message.answer(f"Premium {'выдан' if enabled else 'снят'}: {telegram_id}.")


@router.message(Command("grantprem"))
async def grantprem(message: Message):
    if not _is_admin(message.from_user.id):
        await message.answer("Нет доступа.")
        return
    args = (message.text or "").split(maxsplit=1)
    if len(args) < 2 or not args[1].strip().lstrip("-").isdigit():
        await message.answer("Использование: <code>/grantprem telegram_id</code>")
        return
    await _toggle_premium(message, int(args[1].strip()), True)


@router.message(Command("revokeprem"))
async def revokeprem(message: Message):
    if not _is_admin(message.from_user.id):
        await message.answer("Нет доступа.")
        return
    args = (message.text or "").split(maxsplit=1)
    if len(args) < 2 or not args[1].strip().lstrip("-").isdigit():
        await message.answer("Использование: <code>/revokeprem telegram_id</code>")
        return
    await _toggle_premium(message, int(args[1].strip()), False)


@router.callback_query(F.data == "admin:filters")
async def admin_filters_callback(query: CallbackQuery):
    if not _is_admin(query.from_user.id):
        await query.answer("Нет доступа.", show_alert=True)
        return
    await query.answer()
    await query.message.edit_text(
        "Выбери уровень пользователей:", reply_markup=_admin_keyboard()
    )


@router.callback_query(F.data.startswith("admin:users:"))
async def admin_users_callback(query: CallbackQuery):
    if not _is_admin(query.from_user.id):
        await query.answer("Нет доступа.", show_alert=True)
        return
    _, _, status, raw_page = query.data.split(":")
    if status not in USER_FILTERS or not raw_page.isdigit():
        await query.answer("Некорректный фильтр.", show_alert=True)
        return
    text, keyboard = await _render_users(status, int(raw_page))
    await query.message.edit_text(text, parse_mode="HTML", reply_markup=keyboard)
    await query.answer()


@router.callback_query(F.data.startswith("admin:user:"))
async def admin_user_callback(query: CallbackQuery):
    if not _is_admin(query.from_user.id):
        await query.answer("Нет доступа.", show_alert=True)
        return
    raw_id = query.data.rsplit(":", 1)[-1]
    if not raw_id.isdigit():
        await query.answer("Некорректный ID.", show_alert=True)
        return
    result = await _render_user(int(raw_id))
    if result is None:
        await query.answer("Пользователь не найден.", show_alert=True)
        return
    text, keyboard = result
    await query.message.edit_text(text, parse_mode="HTML", reply_markup=keyboard)
    await query.answer()


async def _callback_user_action(query: CallbackQuery, action: str) -> None:
    if not _is_admin(query.from_user.id):
        await query.answer("Нет доступа.", show_alert=True)
        return
    telegram_id = int(query.data.rsplit(":", 1)[-1])
    if telegram_id in get_settings().admin_id_set:
        await query.answer("Нельзя менять статус администратора.", show_alert=True)
        return
    factory = get_session_factory()
    async with factory() as session:
        user = await repo.get_user_by_tg(session, telegram_id)
        if user is None:
            await query.answer("Пользователь не найден.", show_alert=True)
            return
        if action == "ban":
            user.is_banned = True
            user.ban_reason = None
            user.banned_at = datetime.now(UTC).replace(tzinfo=None)
            user.banned_by = query.from_user.id
        elif action == "unban":
            user.is_banned = False
            user.ban_reason = None
            user.banned_at = None
            user.banned_by = None
        else:
            user.is_premium = not user.is_premium
        kind = action if action in ("ban", "unban") else ("grant" if user.is_premium else "revoke")
        await repo.add_event(
            session, kind, user_id=user.id, detail=f"by admin {query.from_user.id}"
        )
        await session.commit()
    result = await _render_user(telegram_id)
    if result:
        text, keyboard = result
        await query.message.edit_text(text, parse_mode="HTML", reply_markup=keyboard)
    await query.answer("Изменения сохранены.")


@router.callback_query(F.data.startswith("admin:ban:"))
async def admin_ban_callback(query: CallbackQuery):
    await _callback_user_action(query, "ban")


@router.callback_query(F.data.startswith("admin:unban:"))
async def admin_unban_callback(query: CallbackQuery):
    await _callback_user_action(query, "unban")


@router.callback_query(F.data.startswith("admin:premium:"))
async def admin_premium_callback(query: CallbackQuery):
    await _callback_user_action(query, "premium")
