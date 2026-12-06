"""user moderation fields

Revision ID: a13f0c4e7b21
Revises: 74e2b5b890f0
Create Date: 2026-12-05
"""
from typing import Sequence, Union

from alembic import op
import sqlalchemy as sa


revision: str = "a13f0c4e7b21"
down_revision: Union[str, Sequence[str], None] = "74e2b5b890f0"
branch_labels: Union[str, Sequence[str], None] = None
depends_on: Union[str, Sequence[str], None] = None


def upgrade() -> None:
    op.add_column(
        "users",
        sa.Column("is_banned", sa.Boolean(), server_default=sa.false(), nullable=False),
    )
    op.add_column("users", sa.Column("ban_reason", sa.Text(), nullable=True))
    op.add_column("users", sa.Column("banned_at", sa.DateTime(), nullable=True))
    op.add_column("users", sa.Column("banned_by", sa.BigInteger(), nullable=True))
    op.create_index(op.f("ix_users_is_banned"), "users", ["is_banned"], unique=False)


def downgrade() -> None:
    op.drop_index(op.f("ix_users_is_banned"), table_name="users")
    op.drop_column("users", "banned_by")
    op.drop_column("users", "banned_at")
    op.drop_column("users", "ban_reason")
    op.drop_column("users", "is_banned")
