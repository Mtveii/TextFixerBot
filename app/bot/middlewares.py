from __future__ import annotations

from collections.abc import Awaitable, Callable
from typing import Any

from aiogram import BaseMiddleware
from aiogram.types import CallbackQuery, InlineQuery, Message, PreCheckoutQuery, TelegramObject

from app.core.config import get_settings
from app.core.db import get_session_factory
from app.database import repositories as repo


class BannedUserMiddleware(BaseMiddleware):
    async def __call__(
        self,
        handler: Callable[[TelegramObject, dict[str, Any]], Awaitable[Any]],
        event: TelegramObject,
        data: dict[str, Any],
    ) -> Any:
        user = getattr(event, "from_user", None)
        if user is None or user.id in get_settings().admin_id_set:
            return await handler(event, data)

        factory = get_session_factory()
        async with factory() as session:
            account = await repo.get_user_by_tg(session, user.id)
            is_banned = account is not None and account.is_banned
        if not is_banned:
            return await handler(event, data)

        if isinstance(event, Message):
            await event.answer("🚫 Доступ к боту ограничен.")
        elif isinstance(event, CallbackQuery):
            await event.answer("🚫 Доступ к боту ограничен.", show_alert=True)
        elif isinstance(event, InlineQuery):
            await event.answer([], cache_time=1, is_personal=True)
        elif isinstance(event, PreCheckoutQuery):
            await event.answer(ok=False, error_message="Доступ к боту ограничен.")
        return None
