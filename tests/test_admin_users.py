from types import SimpleNamespace
from unittest.mock import AsyncMock

import pytest

from app.bot.middlewares import BannedUserMiddleware
from app.core.db import create_tables, get_session_factory, init_db
from app.database import repositories as repo
from app.database.models import User


@pytest.mark.asyncio
async def test_admin_user_filters_and_ban_middleware(tmp_path, monkeypatch):
    init_db(f"sqlite+aiosqlite:///{tmp_path}/admin.db")
    await create_tables()
    factory = get_session_factory()
    async with factory() as session:
        session.add_all(
            [
                User(telegram_id=101, is_premium=True),
                User(telegram_id=102, is_premium=False),
                User(telegram_id=103, is_premium=False, is_banned=True),
            ]
        )
        await session.commit()

        assert await repo.count_admin_users(session, "all") == 3
        assert [u.telegram_id for u in await repo.list_admin_users(session, "premium")] == [101]
        assert [u.telegram_id for u in await repo.list_admin_users(session, "free")] == [102]
        assert [u.telegram_id for u in await repo.list_admin_users(session, "banned")] == [103]

    import app.bot.middlewares as middleware_module

    monkeypatch.setattr(
        middleware_module, "get_settings", lambda: SimpleNamespace(admin_id_set=set())
    )
    handler = AsyncMock()
    await BannedUserMiddleware()(
        handler,
        SimpleNamespace(from_user=SimpleNamespace(id=103)),
        {},
    )
    handler.assert_not_awaited()

    await BannedUserMiddleware()(
        handler,
        SimpleNamespace(from_user=SimpleNamespace(id=102)),
        {},
    )
    handler.assert_awaited_once()
