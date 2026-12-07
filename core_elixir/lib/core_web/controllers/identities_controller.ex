defmodule CoreWeb.IdentitiesController do
  use CoreWeb, :controller
  alias Core.Accounts.Identities

  def sign_in(conn, params) do
    with {:ok, signed_in} <- Identities.sign_in(params), do: json(conn, signed_in)
  end

  def list(conn, params) do
    with {:ok, identities} <- Identities.list(params["user_id"]), do: json(conn, identities)
  end

  def connect(conn, params) do
    with {:ok, connected} <- Identities.connect(params), do: json(conn, connected)
  end

  def delete(conn, params) do
    with {:ok, deleted} <- Identities.delete(params["user_id"], params["id"], params["sign_in_code_enabled"]),
         do: json(conn, deleted)
  end
end
